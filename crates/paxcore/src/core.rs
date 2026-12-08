//! The core thread: one thread runs the AX.25 engines of all frame ports, the connections and
//! the channels, and talks to the link devices (hostmode, FlexNet). It waits for one thing
//! only, its input channel (commands, frames from the ports, events of the link devices) with
//! the time of the next timer as timeout. Nothing in it waits for the UI: what the UI needs goes
//! out as events, so device and connection work cannot deadlock against the UI.
//!
//! Connections do not know their transport: what differs between a frame port (layer 2 in the
//! engine here) and a link port (layer 2 in the device) is how a link is set up, accepted,
//! fed, ended and saved; those places match on [`Transport`].

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ax25::{Callsign, Engine, EventKind, Reason, State, format_frmr};
use devices::DeviceEvent;
use devices::hostmode::{
    self as hm, DiscLevel as LinkDisc, HostmodeCommand, HostmodeEvent, HostmodeSink, LinkDevice,
    RadioPort, Refusal, RestoredLink, Startup,
};

use crate::api::{
    ChannelInfo, Command, ConnStatus, ConnectError, DisconnectReason, Event, IncomingConnect,
    LinkOpener, LinkParams, LinkStatus, MAX_CHANNELS, MIN_CHANNELS, OutputKind, SavedLink,
    Settings, monitor,
};
use crate::channel::{Channel, Out};
use crate::connection::{Connection, Ctx, DiscAction, DiscLevel, split_path};
use crate::ext::Extensions;
use crate::monitor as mon;
use crate::port::{DeviceStatus, Port, PortInfo, PortSink};
use crate::text;

/// Received frames a connection may have waiting before the link reports busy.
const RX_LIMIT: i64 = 32;
/// I frames handed to layer 2 at most (sent, not yet acknowledged, or waiting).
const TX_LIMIT: usize = 8;
/// Rounds of a port in one go at most, while the engine has output.
const MAX_ROUNDS: usize = 8;
/// Longest wait without a timer.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// How often a connection that waits to disconnect looks at its queues.
const DISC_CHECK: Duration = Duration::from_millis(500);
/// A connect on a link port that the device has not begun by then fails with a timeout.
const LINK_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// Longest wait for the answer of a link device after the deadline: the device took the
/// request but does not answer.
const LINK_ANSWER_GRACE: Duration = Duration::from_secs(30);
/// Handle of a connection on a link port while the device has not yet answered the connect.
const NO_HANDLE: u32 = u32::MAX;

/// What reaches the core thread.
pub(crate) enum Input {
    Command(Command),
    Frame {
        port: u32,
        generation: u64,
        frame: Vec<u8>,
    },
    PortStatus {
        port: u32,
        generation: u64,
        status: DeviceStatus,
        text: String,
    },
    PortFailed {
        port: u32,
        generation: u64,
        text: String,
    },
    /// An event of a link device.
    Link {
        port: u32,
        generation: u64,
        event: HostmodeEvent,
    },
}

/// Called after events have been queued (e.g. to wake a winit event loop through its
/// EventLoopProxy).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The running core: send commands, take events.
pub struct CoreHandle {
    tx: Sender<Input>,
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
}

impl CoreHandle {
    /// Starts the core thread. `waker` is called whenever events are waiting.
    pub fn spawn(settings: Settings, ext: Arc<dyn Extensions>, waker: Option<Waker>) -> CoreHandle {
        let (tx, rx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        let core = Core::new(settings, ext, waker, tx.clone(), etx);
        let thread = std::thread::Builder::new()
            .name("paxcore".into())
            .spawn(move || core.run(rx))
            .expect("start the core thread");
        CoreHandle { tx, events: erx, thread: Some(thread) }
    }

    /// Queues a command; false if the core has ended.
    pub fn send(&self, c: Command) -> bool {
        self.tx.send(Input::Command(c)).is_ok()
    }

    /// The events, for blocking or polling reads.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// All events waiting now.
    pub fn take_events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Ends the core (see [`Command::Shutdown`]) and waits for its thread. Returns the events
    /// not yet taken, the last one is [`Event::Stopped`].
    pub fn shutdown(mut self, keep_links: bool) -> Vec<Event> {
        self.send(Command::Shutdown { keep_links });
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.events.try_iter().collect()
    }
}

impl Drop for CoreHandle {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = self.tx.send(Input::Command(Command::Shutdown { keep_links: false }));
            let _ = t.join();
        }
    }
}

/// A port whose layer 2 is the engine of the core.
struct FramePort {
    transport: Box<dyn Port>,
    engine: Engine,
    service_at: Option<Instant>,
}

/// A connect on a link port waiting for the device's answer.
struct PendingConnect {
    request: u32,
    channel: usize,
    deadline: Instant,
}

/// A port whose layer 2 runs in the device (hostmode TNC, FlexNet).
struct LinkPort {
    device: Option<Box<dyn LinkDevice>>,
    params: LinkParams,
    radio: Vec<RadioPort>,
    pending: Vec<PendingConnect>,
    /// The channel of the Pactor port of a PTC (HostmodeEvent::Info).
    pactor: Option<u16>,
}

impl LinkPort {
    /// Hands a command to the device; false when it has ended.
    fn command(&self, c: HostmodeCommand) -> bool {
        self.device.as_ref().is_some_and(|d| d.command(c))
    }

    /// The radio port for connects and UI frames without a choice: the first one.
    fn default_radio(&self) -> i32 {
        self.radio.first().map_or(-1, |r| r.handle)
    }
}

/// How a port carries its links.
enum Transport {
    Frame(Box<FramePort>),
    Link(LinkPort),
}

struct PortEntry {
    no: u32,
    generation: u64,
    running: bool,
    info: Option<PortInfo>,
    transport: Transport,
}

impl PortEntry {
    fn frame(&mut self) -> Option<&mut FramePort> {
        match &mut self.transport {
            Transport::Frame(f) => Some(f),
            Transport::Link(_) => None,
        }
    }

    fn link(&mut self) -> Option<&mut LinkPort> {
        match &mut self.transport {
            Transport::Link(l) => Some(l),
            Transport::Frame(_) => None,
        }
    }
}

struct Core {
    settings: Settings,
    ext: Arc<dyn Extensions>,
    waker: Option<Waker>,
    input_tx: Sender<Input>,
    events_tx: Sender<Event>,
    ports: Vec<PortEntry>,
    /// The number the monitor shows for a port (`Command::DeviceNumbers`).
    device_numbers: BTreeMap<u32, u32>,
    channels: Vec<Channel>,
    conns: Vec<Connection>,
    events: Vec<Event>,
    start: Instant,
    generation: u64,
    next_request: u32,
    quit: bool,
}

/// The link state as bits of [`LinkStatus::state`].
fn map_state(s: State) -> u8 {
    use State::*;
    let mut r = match s {
        FrameReject => 3,
        RejSent | RejSentDeviceBusy | RejSentRemoteBusy | RejSentBothBusy => 6,
        WaitAck | WaitAckDeviceBusy | WaitAckRemoteBusy | WaitAckBothBusy => 7,
        _ => 0,
    };
    if matches!(
        s,
        DeviceBusy
            | BothBusy
            | WaitAckDeviceBusy
            | WaitAckBothBusy
            | RejSentDeviceBusy
            | RejSentBothBusy
    ) {
        r |= 0x08;
    }
    if matches!(
        s,
        RemoteBusy
            | BothBusy
            | WaitAckRemoteBusy
            | WaitAckBothBusy
            | RejSentRemoteBusy
            | RejSentBothBusy
    ) {
        r |= 0x10;
    }
    r
}

/// The status of the devices crate as the core reports it.
fn device_status(s: devices::DeviceStatus) -> DeviceStatus {
    match s {
        devices::DeviceStatus::Ready => DeviceStatus::Ready,
        devices::DeviceStatus::Init => DeviceStatus::Init,
        devices::DeviceStatus::Error => DeviceStatus::Error,
        devices::DeviceStatus::Inactive => DeviceStatus::Inactive,
    }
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

/// What a station refused for lack of a free channel gets (remote prompt and "all busy").
fn all_busy_text() -> Vec<u8> {
    text::encode(&format!("{}{}\r", text::REMOTE_PROMPT, hm::all_ports_busy()), false)
}

impl Core {
    fn new(
        settings: Settings,
        ext: Arc<dyn Extensions>,
        waker: Option<Waker>,
        input_tx: Sender<Input>,
        events_tx: Sender<Event>,
    ) -> Core {
        let n = settings.channels.clamp(MIN_CHANNELS, MAX_CHANNELS);
        Core {
            settings,
            ext,
            waker,
            input_tx,
            events_tx,
            ports: Vec::new(),
            device_numbers: BTreeMap::new(),
            channels: (0..=n).map(Channel::new).collect(),
            conns: Vec::new(),
            events: Vec::new(),
            start: Instant::now(),
            generation: 0,
            next_request: 1,
            quit: false,
        }
    }

    fn run(mut self, rx: Receiver<Input>) {
        self.events.push(Event::Channels(self.channels.len() - 1));
        self.flush();
        while !self.quit {
            let wait = self.next_wait();
            match rx.recv_timeout(wait) {
                Ok(i) => {
                    self.input(i);
                    while !self.quit {
                        match rx.try_recv() {
                            Ok(i) => self.input(i),
                            Err(_) => break,
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if !self.quit {
                self.run_ports();
            }
            self.flush();
        }
        self.events.push(Event::Stopped);
        self.flush();
    }

    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn flush(&mut self) {
        if self.events.is_empty() {
            return;
        }
        for e in self.events.drain(..) {
            let _ = self.events_tx.send(e);
        }
        if let Some(w) = &self.waker {
            w();
        }
    }

    fn next_wait(&self) -> Duration {
        let now = Instant::now();
        let mut d = MAX_WAIT;
        for p in self.ports.iter().filter(|p| p.running) {
            match &p.transport {
                Transport::Frame(f) => {
                    if let Some(t) = f.engine.next_timeout() {
                        d = d.min(Duration::from_millis(t as u64));
                    }
                    if let Some(t) = f.service_at {
                        d = d.min(t.saturating_duration_since(now));
                    }
                }
                Transport::Link(l) => {
                    for pc in &l.pending {
                        let t = pc.deadline + LINK_ANSWER_GRACE;
                        d = d.min(t.saturating_duration_since(now));
                    }
                }
            }
        }
        for c in &self.conns {
            if c.disc_level == DiscLevel::End {
                d = d.min(DISC_CHECK);
            }
            for t in [c.wake, c.watcher_wake].into_iter().flatten() {
                d = d.min(t.saturating_duration_since(now));
            }
        }
        d
    }

    /// The number of the device of port `no` as the monitor shows it.
    fn device_number(&self, no: u32) -> u32 {
        self.device_numbers.get(&no).copied().unwrap_or(no)
    }

    fn port_index(&self, no: u32) -> Option<usize> {
        self.ports.iter().position(|p| p.no == no)
    }

    fn conn_index(&self, port: u32, handle: u32) -> Option<usize> {
        self.conns.iter().position(|c| c.port == port && c.handle == handle)
    }

    fn channel_conn(&self, channel: usize) -> Option<usize> {
        self.conns.iter().position(|c| c.channel == channel)
    }

    /// Calls `f` with the connection and its channel output.
    fn with_conn<R>(&mut self, ci: usize, f: impl FnOnce(&mut Connection, &mut Ctx) -> R) -> R {
        let Core { conns, channels, events, settings, ext, .. } = self;
        let c = &mut conns[ci];
        let mut cx = Ctx {
            out: Out { events, chan: &mut channels[c.channel] },
            ext: ext.as_ref(),
            settings,
        };
        f(c, &mut cx)
    }

    fn out(&mut self, channel: usize) -> Out<'_> {
        Out { events: &mut self.events, chan: &mut self.channels[channel] }
    }

    /// The next free connection channel.
    fn next_free_channel(&self) -> Option<usize> {
        (1..self.channels.len()).find(|&n| !self.channels[n].used && !self.channels[n].reserved)
    }

    fn own_calls(&self) -> Vec<String> {
        self.settings
            .my_calls
            .iter()
            .flat_map(|m| m.ssids.iter().map(|&s| m.with_ssid(s)))
            .collect()
    }

    /// The own calls for a link device: each call with its SSIDs.
    fn link_calls(&self) -> Vec<Vec<String>> {
        self.settings
            .my_calls
            .iter()
            .map(|m| m.ssids.iter().map(|&s| m.with_ssid(s)).collect())
            .collect()
    }

    /// Takes a new connection into the list and its channel.
    fn add_connection(&mut self, c: Connection) -> usize {
        self.channels[c.channel].used = true;
        self.conns.push(c);
        self.conns.len() - 1
    }

    /// A new connection with the defaults of the settings and its remote commands.
    fn new_connection(
        &self,
        port: u32,
        handle: u32,
        channel: usize,
        my_call: &str,
        path: &str,
        outgoing: bool,
    ) -> Connection {
        let mut c = Connection::new(port, handle, channel, my_call, path, outgoing);
        c.local_echo = self.settings.local_echo;
        c.pactor = self.is_pactor(port, handle);
        c.remote = self.ext.remote_commands(&c.info());
        c.watcher = self.ext.line_watcher(&c.info());
        c
    }

    /// Whether `handle` is the Pactor channel of the link port `port`.
    fn is_pactor(&self, port: u32, handle: u32) -> bool {
        self.port_index(port).is_some_and(|i| match &self.ports[i].transport {
            Transport::Link(l) => l.pactor.is_some_and(|p| u32::from(p) == handle),
            Transport::Frame(_) => false,
        })
    }

    // -----------------------------------------------------------------------------------------
    // Input

    fn input(&mut self, i: Input) {
        match i {
            Input::Command(c) => self.command(c),
            Input::Frame { port, generation, frame } => {
                let now = self.now_ms();
                if let Some(f) = self
                    .ports
                    .iter_mut()
                    .find(|p| p.no == port && p.generation == generation && p.running)
                    .and_then(PortEntry::frame)
                    && !frame.is_empty()
                {
                    f.engine.tick(now);
                    f.engine.input(&frame);
                }
            }
            Input::PortStatus { port, generation, status, text } => {
                if let Some(p) =
                    self.ports.iter().find(|p| p.no == port && p.generation == generation)
                {
                    let info = p.info.clone();
                    self.events.push(Event::PortStatus { port, status, text, info });
                }
            }
            Input::PortFailed { port, generation, text } => {
                if let Some(i) = self
                    .ports
                    .iter()
                    .position(|p| p.no == port && p.generation == generation && p.running)
                {
                    self.stop_port(i, false, Some(text), false);
                }
            }
            Input::Link { port, generation, event } => {
                if let Some(i) =
                    self.ports.iter().position(|p| p.no == port && p.generation == generation)
                {
                    self.link_event(i, event);
                }
            }
        }
    }

    fn command(&mut self, c: Command) {
        match c {
            Command::Settings(s) => {
                let n = s.channels;
                let old = std::mem::replace(&mut self.settings, s);
                let calls = self.own_calls();
                let link_calls = self.link_calls();
                let flags = self.settings.monitor;
                let mon = flags & monitor::ENABLED != 0;
                for p in &mut self.ports {
                    match &mut p.transport {
                        Transport::Frame(f) => {
                            f.engine.set_own_calls(&calls);
                            f.engine.set_monitoring(mon);
                        }
                        Transport::Link(l) => {
                            if old.my_calls != self.settings.my_calls {
                                l.command(HostmodeCommand::OwnCalls(link_calls.clone()));
                            }
                            if old.monitor != flags {
                                l.command(HostmodeCommand::Monitor(flags));
                            }
                        }
                    }
                }
                if n != self.channels.len() - 1 {
                    self.set_channels(n);
                }
            }
            Command::AddPort { port, transport, params, saved } => {
                self.add_port(port, transport, params, saved)
            }
            Command::AddLinkPort { port, open, params, saved } => {
                self.add_link_port(port, open, params, saved)
            }
            Command::RemovePort { port } => {
                if let Some(i) = self.port_index(port) {
                    self.remove_port(i);
                    self.events.push(Event::PortStatus {
                        port,
                        status: DeviceStatus::Inactive,
                        text: DeviceStatus::Inactive.text().into(),
                        info: None,
                    });
                }
            }
            Command::SetParams { port, params } => {
                if let Some(f) = self.port_index(port).and_then(|i| self.ports[i].frame()) {
                    f.engine.set_params(params);
                }
            }
            Command::SetChannels(n) => self.set_channels(n),
            Command::Connect { channel, port, my_call, path } => {
                self.connect_command(channel, port, None, &my_call, &path)
            }
            Command::ConnectRadio { channel, port, radio, my_call, path } => {
                self.connect_command(channel, port, Some(radio), &my_call, &path)
            }
            Command::Disconnect { channel } => self.disconnect(channel),
            Command::SendText { channel, text } => {
                if channel == 0 {
                    self.send_ui(&text);
                } else if let Some(ci) = self.channel_conn(channel) {
                    let dos = self.channels[channel].send_dos;
                    self.with_conn(ci, |c, cx| c.send_text(&text, dos, cx));
                }
            }
            Command::SendTextBlock { channel, text } => {
                if channel > 0
                    && let Some(ci) = self.channel_conn(channel)
                {
                    self.with_conn(ci, |c, cx| c.send_text(&text, false, cx));
                }
            }
            Command::SendCommand { channel, text } => {
                if let Some(ci) = self.channel_conn(channel) {
                    let dos = self.channels[channel].send_dos;
                    self.with_conn(ci, |c, cx| {
                        c.send_text_data(&text::encode(&text, dos), true, false, false, cx)
                    });
                }
            }
            Command::SendBytes { channel, data } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.conns[ci].send_raw(&data);
                }
            }
            Command::SetBusy { channel, busy } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.conns[ci].busy = busy;
                }
            }
            Command::SetSendDos { channel, on } => {
                if let Some(c) = self.channels.get_mut(channel) {
                    c.send_dos = on;
                }
            }
            Command::SetShowDos { channel, on } => {
                if let Some(c) = self.channels.get_mut(channel) {
                    c.show_dos = on;
                }
            }
            Command::Reserve { channel, reserved } => {
                if let Some(c) = self.channels.get_mut(channel).filter(|_| channel > 0) {
                    c.reserved = reserved;
                }
            }
            Command::DeviceNumbers(ports) => {
                self.device_numbers = ports
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, p)| Some((p?, i as u32)))
                    .collect();
            }
            Command::SetLocalEcho { channel, on } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| {
                        c.local_echo = on;
                        c.report(&mut cx.out);
                    });
                }
            }
            Command::StartProtocol { channel, protocol } => {
                if let Some(ci) = self.channel_conn(channel)
                    && self.conns[ci].status == ConnStatus::Connected
                {
                    self.with_conn(ci, |c, cx| c.start_protocol(protocol, cx));
                }
            }
            Command::CancelTransfer { channel } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| c.cancel_protocol(cx));
                }
            }
            Command::SetInitCommands { port, lines } => {
                if let Some(l) = self.port_index(port).and_then(|i| self.ports[i].link()) {
                    l.command(HostmodeCommand::InitCommands(lines));
                }
            }
            Command::SetDeinitCommands { port, lines } => {
                if let Some(l) = self.port_index(port).and_then(|i| self.ports[i].link()) {
                    l.command(HostmodeCommand::DeinitCommands(lines));
                }
            }
            Command::SetKeepalive { port, seconds } => {
                if let Some(i) = self.port_index(port)
                    && let Transport::Frame(f) = &mut self.ports[i].transport
                {
                    f.transport.set_keepalive(seconds);
                }
            }
            Command::PactorBreakIn { channel } => {
                self.link_command(channel, |handle| HostmodeCommand::PactorBreakIn { handle })
            }
            Command::PactorChangeOver { channel } => {
                self.link_command(channel, |handle| HostmodeCommand::PactorChangeOver { handle })
            }
            Command::Shutdown { keep_links } => self.shutdown(keep_links),
        }
    }

    /// A command for the link of a channel on a link port.
    fn link_command(&mut self, channel: usize, f: impl FnOnce(u16) -> HostmodeCommand) {
        let Some(ci) = self.channel_conn(channel) else {
            return;
        };
        let (port, handle) = (self.conns[ci].port, self.conns[ci].handle);
        let Ok(h) = u16::try_from(handle) else {
            return;
        };
        if let Some(l) = self.port_index(port).and_then(|i| self.ports[i].link()) {
            l.command(f(h));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Ports

    fn add_port(
        &mut self,
        no: u32,
        transport: Box<dyn Port>,
        params: ax25::Params,
        saved: Vec<SavedLink>,
    ) {
        if let Some(i) = self.port_index(no) {
            self.remove_port(i);
        }
        self.generation += 1;
        let mut engine = Engine::new();
        engine.set_params(params);
        engine.set_own_calls(&self.own_calls());
        engine.set_monitoring(self.settings.monitor & monitor::ENABLED != 0);
        let mut f = FramePort { transport, engine, service_at: None };
        let sink = PortSink { tx: self.input_tx.clone(), port: no, generation: self.generation };
        self.events.push(Event::PortStatus {
            port: no,
            status: DeviceStatus::Init,
            text: DeviceStatus::Init.text().into(),
            info: None,
        });
        let opened = f.transport.open(sink);
        let mut p = PortEntry {
            no,
            generation: self.generation,
            running: false,
            info: None,
            transport: Transport::Frame(Box::new(f)),
        };
        match opened {
            Ok(info) => {
                let text = if info.ready_text.is_empty() {
                    DeviceStatus::Ready.text().to_string()
                } else {
                    format!("{} - {}", DeviceStatus::Ready.text(), info.ready_text)
                };
                p.running = true;
                p.info = Some(info.clone());
                // the first tick only sets the start
                let now = self.now_ms();
                if let Some(f) = p.frame() {
                    f.engine.tick(now);
                }
                self.ports.push(p);
                self.events.push(Event::PortStatus {
                    port: no,
                    status: DeviceStatus::Ready,
                    text,
                    info: Some(info),
                });
                self.resume_links(no, saved);
            }
            Err(e) => {
                let text = format!("{} - {e}", DeviceStatus::Error.text());
                self.ports.push(p);
                self.events.push(Event::PortStatus {
                    port: no,
                    status: DeviceStatus::Error,
                    text,
                    info: None,
                });
                // the saved links are lost
                for s in saved {
                    self.drop_saved(&s);
                }
            }
        }
    }

    /// Adds a link port: the device starts in its own thread and reports through the input
    /// channel of the core. The saved links come back as connections at once; the device
    /// checks them and reports those the TNC no longer has as disconnected.
    fn add_link_port(
        &mut self,
        no: u32,
        open: LinkOpener,
        params: LinkParams,
        saved: Vec<SavedLink>,
    ) {
        if let Some(i) = self.port_index(no) {
            self.remove_port(i);
        }
        self.generation += 1;
        let generation = self.generation;
        self.events.push(Event::PortStatus {
            port: no,
            status: DeviceStatus::Init,
            text: DeviceStatus::Init.text().into(),
            info: None,
        });

        // the connections of the saved links (Restore)
        let mut restored = Vec::new();
        for s in saved {
            let ch = self.restore_channel(s.channel);
            let (Some(ch), Ok(handle)) = (ch, u16::try_from(s.handle)) else {
                self.drop_saved(&s);
                continue;
            };
            let mut c = Connection::new(no, s.handle, ch, &s.my_call, &s.path, s.outgoing);
            c.real_path = s.real_path.clone();
            c.history = s.history.clone();
            c.station_type = s.station_type;
            c.local_echo = s.local_echo;
            c.bin_mode = s.bin_mode;
            c.send_connect_text = false;
            c.remote = self.ext.remote_commands(&c.info());
            c.watcher = self.ext.line_watcher(&c.info());
            restored.push(RestoredLink {
                handle,
                path: s.real_path.clone(),
                my_call: s.my_call.clone(),
            });
            let ci = self.add_connection(c);
            self.with_conn(ci, |c, cx| c.established(true, cx));
        }

        let tx = self.input_tx.clone();
        let sink = HostmodeSink::new(move |event| {
            tx.send(Input::Link { port: no, generation, event }).is_ok()
        });
        let startup =
            Startup { monitor: self.settings.monitor, own_calls: self.link_calls(), restored };
        let device = open(sink, startup);
        self.ports.push(PortEntry {
            no,
            generation,
            running: true,
            info: None,
            transport: Transport::Link(LinkPort {
                device: Some(device),
                params,
                radio: Vec::new(),
                pending: Vec::new(),
                pactor: None,
            }),
        });
    }

    /// A saved link that cannot continue: its connection ends with a link failure.
    fn drop_saved(&mut self, s: &SavedLink) {
        let Some(ch) = self.restore_channel(s.channel) else {
            return;
        };
        let mut c = Connection::new(s.port, s.handle, ch, &s.my_call, &s.path, s.outgoing);
        c.status = ConnStatus::Connected;
        let mut out = Out { events: &mut self.events, chan: &mut self.channels[ch] };
        c.disconnected(DisconnectReason::LinkFailure, self.settings.timestamp, &mut out);
    }

    /// The channel a restored connection had, if free, else the next free one.
    fn restore_channel(&self, ch: usize) -> Option<usize> {
        if ch >= 1 && ch < self.channels.len() && !self.channels[ch].used {
            Some(ch)
        } else {
            self.next_free_channel()
        }
    }

    /// The links kept at the last end of the program continue.
    fn resume_links(&mut self, port: u32, saved: Vec<SavedLink>) {
        let Some(pi) = self.port_index(port) else {
            return;
        };
        for s in saved {
            let Some(ch) = self.restore_channel(s.channel) else {
                continue;
            };
            let imported =
                self.ports[pi].frame().is_some_and(|f| f.engine.import_link(s.handle, &s.l2));
            if !imported {
                self.drop_saved(&s);
                continue;
            }
            let mut c = Connection::new(port, s.handle, ch, &s.my_call, &s.path, s.outgoing);
            c.real_path = s.real_path.clone();
            c.history = s.history.clone();
            c.station_type = s.station_type;
            c.local_echo = s.local_echo;
            c.bin_mode = s.bin_mode;
            c.send_connect_text = false;
            c.remote = self.ext.remote_commands(&c.info());
            c.watcher = self.ext.line_watcher(&c.info());
            let ci = self.add_connection(c);
            self.with_conn(ci, |c, cx| c.established(true, cx));
        }
    }

    /// Ends the links and connections of a port. Frame port: `send`: the last frames (DISC)
    /// still go out; `failure` closes the transport with this error status. Link port: the
    /// device is closed; `keep_links` leaves its links in the TNC or kernel.
    fn stop_port(&mut self, i: usize, send: bool, failure: Option<String>, keep_links: bool) {
        let no = self.ports[i].no;
        let mut reason = DisconnectReason::Normal;
        match &mut self.ports[i].transport {
            Transport::Frame(f) => {
                f.engine.kill_all();
                let out = f.engine.take_outbox();
                if send {
                    for fr in out {
                        f.transport.send(&fr);
                    }
                }
                let evs = f.engine.take_events();
                for e in evs {
                    self.engine_event(i, e);
                }
            }
            Transport::Link(l) => {
                if let Some(mut d) = l.device.take() {
                    d.close(keep_links);
                } else {
                    // the device has ended by itself
                    reason = DisconnectReason::LinkFailure;
                }
                self.fail_pending(i, ConnectError::DeviceError);
            }
        }
        // connections whose link did not exist (any more)
        while let Some(ci) = self.conns.iter().position(|c| c.port == no) {
            self.end_connection(ci, reason);
        }
        let p = &mut self.ports[i];
        p.running = false;
        if let Some(f) = p.frame() {
            f.service_at = None;
            if failure.is_some() {
                f.transport.close();
            }
        }
        if let Some(t) = failure {
            let text = format!("{} - {t}", DeviceStatus::Error.text());
            self.events.push(Event::PortStatus {
                port: no,
                status: DeviceStatus::Error,
                text,
                info: None,
            });
        }
    }

    /// Ends the links of a port, closes it and takes it out of the list.
    fn remove_port(&mut self, i: usize) {
        if self.ports[i].running {
            self.stop_port(i, true, None, false);
        }
        if let Some(f) = self.ports.remove(i).frame() {
            f.transport.close();
        }
    }

    // -----------------------------------------------------------------------------------------
    // Channels

    /// Sets the number of channels: channels in use at the end stay.
    fn set_channels(&mut self, n: usize) {
        let n = n.clamp(MIN_CHANNELS, MAX_CHANNELS);
        let mut count = self.channels.len() - 1;
        if n < count {
            while count > n && !self.channels[count].used {
                self.channels.pop();
                count -= 1;
            }
        } else {
            while count < n {
                count += 1;
                self.channels.push(Channel::new(count));
            }
        }
        self.events.push(Event::Channels(count));
    }

    // -----------------------------------------------------------------------------------------
    // Connections

    /// The own calls to try for a connect: with SSID only this one, else the
    /// SSIDs set for the call, else all.
    fn ssid_candidates(&self, my_call: &str) -> Vec<String> {
        let m = my_call.trim().to_ascii_uppercase();
        if m.contains('-') {
            return vec![Callsign::parse(&m).map(|c| c.to_string()).unwrap_or(m)];
        }
        match self.settings.my_calls.iter().find(|c| c.call == m) {
            Some(c) => c.ssids.iter().map(|&s| c.with_ssid(s)).collect(),
            None => (0..16).map(|s| if s == 0 { m.clone() } else { format!("{m}-{s}") }).collect(),
        }
    }

    /// Command::Connect and Command::ConnectRadio: the answer now, or (link port) once the
    /// device has answered.
    fn connect_command(
        &mut self,
        channel: Option<usize>,
        port: u32,
        radio: Option<i32>,
        my_call: &str,
        path: &str,
    ) {
        let (channel, result) = match self.connect(channel, port, radio, my_call, path) {
            Ok(Some(ch)) => (ch, Ok(())),
            Ok(None) => return,
            Err((ch, e)) => (ch, Err(e)),
        };
        self.events.push(Event::ConnectResult { channel, result });
    }

    /// Starts a connect. Ok(Some): the channel used; Ok(None): a link port has the request,
    /// the answer follows.
    fn connect(
        &mut self,
        channel: Option<usize>,
        port: u32,
        radio: Option<i32>,
        my_call: &str,
        path: &str,
    ) -> Result<Option<usize>, (usize, ConnectError)> {
        let pi = self.port_index(port).ok_or((0, ConnectError::NoDevice))?;
        let ch = match channel {
            Some(c) if c >= 1 && c < self.channels.len() && !self.channels[c].used => c,
            _ => self.next_free_channel().ok_or((0, ConnectError::NoFreeChannel))?,
        };
        if !self.ports[pi].running {
            return Err((ch, ConnectError::DeviceError));
        }
        let (call, digis) = split_path(path);
        if call.is_empty() {
            return Err((ch, ConnectError::Unknown));
        }
        let path = if digis.is_empty() { call.clone() } else { format!("{call} {digis}") };
        let candidates = self.ssid_candidates(my_call);
        if let Some(f) = self.ports[pi].frame() {
            for me in candidates {
                match f.engine.connect(&me, &path) {
                    Ok(h) => {
                        let c = self.new_connection(port, h, ch, &me, &path, true);
                        let ci = self.add_connection(c);
                        self.with_conn(ci, |c, cx| c.report(&mut cx.out));
                        return Ok(Some(ch));
                    }
                    Err(ax25::ConnectError::Exists) => continue,
                    Err(ax25::ConnectError::BadCall) => return Err((ch, ConnectError::Unknown)),
                }
            }
            return Err((ch, ConnectError::NoSsid));
        }

        // link port: own calls already connected to the station are left out; the TNC skips
        // further ones it finds connected ("STATION ALREADY CONNECTED")
        let candidates: Vec<String> = candidates
            .into_iter()
            .filter(|me| {
                !self.conns.iter().any(|c| {
                    c.port == port && c.my_call == *me && split_path(&c.real_path).0 == call
                })
            })
            .collect();
        let Some(first) = candidates.first().cloned() else {
            return Err((ch, ConnectError::NoSsid));
        };
        let request = self.next_request;
        self.next_request = self.next_request.wrapping_add(1).max(1);
        let deadline = Instant::now() + LINK_CONNECT_TIMEOUT;
        let Some(l) = self.ports[pi].link() else {
            return Err((ch, ConnectError::NoDevice));
        };
        let sent = l.command(HostmodeCommand::Connect {
            request,
            port: radio.unwrap_or_else(|| l.default_radio()),
            path: path.clone(),
            my_calls: candidates,
            deadline,
        });
        if !sent {
            return Err((ch, ConnectError::DeviceError));
        }
        l.pending.push(PendingConnect { request, channel: ch, deadline });
        let remote_possible = !l.params.remote_after_idle;
        let mut c = self.new_connection(port, NO_HANDLE, ch, &first, &path, true);
        c.remote_possible = remote_possible;
        let ci = self.add_connection(c);
        self.with_conn(ci, |c, cx| c.report(&mut cx.out));
        Ok(None)
    }

    /// The answer of a link device to a connect.
    fn link_connect_result(
        &mut self,
        pi: usize,
        request: u32,
        result: Result<(u16, String), hm::ConnectError>,
    ) {
        let no = self.ports[pi].no;
        let Some(l) = self.ports[pi].link() else {
            return;
        };
        let pending =
            l.pending.iter().position(|p| p.request == request).map(|k| l.pending.remove(k));
        let ci = pending.and_then(|p| {
            self.conns
                .iter()
                .position(|c| c.port == no && c.handle == NO_HANDLE && c.channel == p.channel)
        });
        let Some(ci) = ci else {
            // given up meanwhile: a link set up late is ended again
            if let (Ok((handle, _)), Some(l)) = (result, self.ports[pi].link()) {
                l.command(HostmodeCommand::Disconnect { handle, level: LinkDisc::Cancel });
            }
            return;
        };
        match result {
            Ok((handle, my_call)) => {
                let pactor = self.is_pactor(no, u32::from(handle));
                let channel = self.with_conn(ci, |c, cx| {
                    c.handle = u32::from(handle);
                    c.pactor = pactor;
                    c.my_call = my_call.trim().to_ascii_uppercase();
                    c.report(&mut cx.out);
                    c.channel
                });
                self.events.push(Event::ConnectResult { channel, result: Ok(()) });
            }
            Err(e) => self.drop_pending_connection(ci, connect_error(e)),
        }
    }

    /// A connect on a link port that failed before a link existed: the channel is free again
    /// without a disconnect text.
    fn drop_pending_connection(&mut self, ci: usize, e: ConnectError) {
        let c = self.conns.remove(ci);
        let channel = c.channel;
        self.channels[channel].used = false;
        self.events.push(Event::Channel(ChannelInfo { channel, ..ChannelInfo::default() }));
        self.events.push(Event::ConnectResult { channel, result: Err(e) });
    }

    /// Fails the connects of a link port still waiting for the device.
    fn fail_pending(&mut self, pi: usize, e: ConnectError) {
        let no = self.ports[pi].no;
        let Some(l) = self.ports[pi].link() else {
            return;
        };
        for p in std::mem::take(&mut l.pending) {
            if let Some(ci) = self
                .conns
                .iter()
                .position(|c| c.port == no && c.handle == NO_HANDLE && c.channel == p.channel)
            {
                self.drop_pending_connection(ci, e);
            }
        }
    }

    /// Disconnects a channel: the next disconnect level on its port.
    fn disconnect(&mut self, channel: usize) {
        let Some(ci) = self.channel_conn(channel) else {
            return;
        };
        let (port, h) = (self.conns[ci].port, self.conns[ci].handle);
        let Some(pi) = self.port_index(port) else {
            return;
        };
        if h == NO_HANDLE {
            // a link port has not answered the connect yet: give it up; a link set up later
            // is ended again
            if let Some(l) = self.ports[pi].link() {
                l.pending.retain(|p| p.channel != channel);
            }
            self.end_connection(ci, DisconnectReason::Normal);
            return;
        }
        let action = self.conns[ci].disconnect_step();
        // the disconnect sound also on the second level, not on the kill
        if matches!(action, DiscAction::Now) {
            self.events.push(Event::DisconnectAgain { channel });
        }
        match &mut self.ports[pi].transport {
            Transport::Frame(f) => match action {
                DiscAction::Nothing => return,
                DiscAction::Now => f.engine.disconnect(h, true),
                DiscAction::Kill => f.engine.kill(h),
            },
            Transport::Link(l) => {
                let level = match action {
                    DiscAction::Nothing => return,
                    DiscAction::Now => LinkDisc::Cancel,
                    DiscAction::Kill => LinkDisc::Kill,
                };
                let sent = u16::try_from(h)
                    .is_ok_and(|handle| l.command(HostmodeCommand::Disconnect { handle, level }));
                if level == LinkDisc::Kill || !sent {
                    // the connection ends at once, whatever the device reports later
                    self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
                    self.end_connection(ci, DisconnectReason::Normal);
                    return;
                }
            }
        }
        self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
    }

    /// Removes a connection and frees its channel.
    fn end_connection(&mut self, ci: usize, reason: DisconnectReason) {
        let mut c = self.conns.remove(ci);
        let ch = c.channel;
        self.channels[ch].used = false;
        let mut out = Out { events: &mut self.events, chan: &mut self.channels[ch] };
        c.disconnected(reason, self.settings.timestamp, &mut out);
    }

    /// Text in the monitor channel: UI frames.
    fn send_ui(&mut self, text: &str) {
        let s = &self.settings;
        let msg = if s.ui_destination.is_empty() {
            Some(i18n::tr!(i18n::channel::NO_UI_DESTINATION))
        } else if s.ui_my_call.is_empty() {
            Some(i18n::tr!(i18n::channel::NO_UI_MYCALL))
        } else {
            None
        };
        if let Some(m) = msg {
            self.events.push(Event::Message(m.to_string()));
            return;
        }
        // the radio channel whose ID is the UI port
        let id = s.ui_radio.as_str();
        let by_id = (!id.is_empty())
            .then(|| {
                self.ports.iter().enumerate().find_map(|(i, p)| {
                    if !p.running {
                        return None;
                    }
                    match &p.transport {
                        Transport::Frame(_) => {
                            p.info.as_ref().is_some_and(|info| info.id == id).then_some((i, None))
                        }
                        Transport::Link(l) => {
                            l.radio.iter().find(|r| r.id == id).map(|r| (i, Some(r.handle)))
                        }
                    }
                })
            })
            .flatten();
        let target = by_id.or_else(|| {
            s.ui_port
                .and_then(|p| self.port_index(p))
                .filter(|&i| self.ports[i].running)
                .map(|i| (i, None))
        });
        let Some((pi, radio)) = target else {
            self.events.push(Event::Message(i18n::tr!(i18n::channel::NO_UI_PORT).to_string()));
            return;
        };
        let data = text::encode(text, self.channels[0].send_dos);
        let (me, dest) = (self.settings.ui_my_call.clone(), self.settings.ui_destination.clone());
        match &mut self.ports[pi].transport {
            Transport::Frame(f) => f.engine.send_ui(&me, &dest, &data),
            Transport::Link(l) => l.command(HostmodeCommand::SendUi {
                port: radio.unwrap_or_else(|| l.default_radio()),
                dest,
                my_call: me,
                text: data,
            }),
        };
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

    /// An incoming connect, or a link set up again by a SABM (`reset`): a new connection on
    /// the next free channel.
    fn incoming(&mut self, pi: usize, handle: u32, my_call: &str, path: &str, reset: bool) {
        let port = self.ports[pi].no;
        let policy = self.incoming_policy(path);
        let free = self.next_free_channel();
        let Some(f) = self.ports[pi].frame() else {
            return;
        };
        let e = &mut f.engine;
        match policy {
            IncomingConnect::Accept => {
                if !reset {
                    e.accept(handle);
                }
                let Some(ch) = free else {
                    e.send_data(handle, &all_busy_text());
                    e.disconnect(handle, false);
                    return;
                };
                let c = self.new_connection(port, handle, ch, my_call, path, false);
                let ci = self.add_connection(c);
                self.with_conn(ci, |c, cx| c.established(false, cx));
            }
            IncomingConnect::Ignore => {
                if reset {
                    e.disconnect(handle, true)
                } else {
                    e.refuse(handle, false)
                }
            }
            IncomingConnect::Busy => {
                if reset {
                    e.disconnect(handle, true)
                } else {
                    e.refuse(handle, true)
                }
            }
        }
    }

    /// A link a link device does not know yet: a station connected to us, or a link found on
    /// the TNC, an incoming QSO of FlexNet.
    fn link_incoming(
        &mut self,
        pi: usize,
        handle: u16,
        path: &str,
        my_call: &str,
        connect_text: bool,
    ) {
        let port = self.ports[pi].no;
        if let Some(ci) = self.conn_index(port, u32::from(handle)) {
            // the device has forgotten the old link on this handle
            self.end_connection(ci, DisconnectReason::Normal);
        }
        let policy = self.incoming_policy(path);
        let free = self.next_free_channel();
        let Some(l) = self.ports[pi].link() else {
            return;
        };
        let how = match (policy, free) {
            (IncomingConnect::Accept, Some(ch)) => {
                l.command(HostmodeCommand::Accept { handle });
                let remote_possible = !l.params.remote_after_idle;
                let mut c = self.new_connection(port, u32::from(handle), ch, my_call, path, false);
                c.send_connect_text = connect_text;
                c.remote_possible = remote_possible;
                let ci = self.add_connection(c);
                self.with_conn(ci, |c, cx| c.established(false, cx));
                return;
            }
            (IncomingConnect::Ignore, _) => Refusal::Ignore,
            // busy, or no free channel
            _ => Refusal::Busy { text: all_busy_text() },
        };
        l.command(HostmodeCommand::Refuse { handle, how });
    }

    // -----------------------------------------------------------------------------------------
    // The rounds

    fn run_ports(&mut self) {
        for i in 0..self.ports.len() {
            if !self.ports[i].running {
                continue;
            }
            if self.ports[i].link().is_some() {
                self.link_round(i);
                continue;
            }
            for _ in 0..MAX_ROUNDS {
                self.round(i);
                let more = self
                    .ports
                    .get_mut(i)
                    .is_some_and(|p| p.running && p.frame().is_some_and(|f| f.engine.has_output()));
                if !more {
                    break;
                }
            }
            self.service(i);
        }
    }

    fn service(&mut self, i: usize) {
        let Some(p) = self.ports.get_mut(i) else {
            return;
        };
        if !p.running {
            return;
        }
        let Some(f) = p.frame() else {
            return;
        };
        let now = Instant::now();
        if f.service_at.is_some_and(|t| t > now) {
            return;
        }
        match f.transport.service(now) {
            Ok(d) => f.service_at = d.map(|d| now + d),
            Err(e) => self.stop_port(i, false, Some(e.to_string()), false),
        }
    }

    /// One round of a frame port: timers, data to send, engine processing, frames out, events,
    /// the state of the links.
    fn round(&mut self, i: usize) {
        let now = self.now_ms();
        let no = self.ports[i].no;
        let mon = self.settings.monitor & monitor::ENABLED != 0;
        {
            let Core { ports, conns, channels, events, settings, ext, .. } = self;
            let Some(p) = ports[i].frame() else {
                return;
            };
            p.engine.set_monitoring(mon);
            p.engine.tick(now);
            for c in conns.iter_mut().filter(|c| c.port == no) {
                // a running protocol may send more now or has a timer due
                if c.protocol.is_some() || c.watcher_busy() {
                    let mut cx = Ctx {
                        out: Out { events, chan: &mut channels[c.channel] },
                        ext: ext.as_ref(),
                        settings,
                    };
                    if c.protocol.is_some() {
                        c.poll_protocol(&mut cx);
                    }
                    c.poll_watcher(&mut cx);
                }
                p.engine.set_host_room(c.handle, if c.busy { 0 } else { RX_LIMIT });
                let Some(info) = p.engine.link_info(c.handle) else {
                    continue;
                };
                let mut unack = info.unack;
                while unack < TX_LIMIT {
                    let Some(d) = c.device_queue.front() else {
                        break;
                    };
                    if !p.engine.send_data(c.handle, d) {
                        break;
                    }
                    c.device_queue.pop_front();
                    unack += 1;
                }
            }
            p.engine.process();
            for f in p.engine.take_outbox() {
                p.transport.send(&f);
            }
        }
        let evs = match self.ports[i].frame() {
            Some(f) => f.engine.take_events(),
            None => Vec::new(),
        };
        for e in evs {
            self.engine_event(i, e);
        }
        self.link_states(i);
    }

    /// Status of the links of a frame port for the status bar, and the disconnect after the
    /// data.
    fn link_states(&mut self, i: usize) {
        let no = self.ports[i].no;
        let mut ci = 0;
        while ci < self.conns.len() {
            if self.conns[ci].port != no {
                ci += 1;
                continue;
            }
            let h = self.conns[ci].handle;
            let Some(info) = self.ports[i].frame().and_then(|f| f.engine.link_info(h)) else {
                ci += 1;
                continue;
            };
            let c = &mut self.conns[ci];
            c.unack = info.unack;
            let ls = LinkStatus {
                state: map_state(info.state),
                unack: info.unack + c.device_queue.len(),
                tries: info.tries,
                frack: Some((info.t1 + 500) / 1000),
                max_frame: Some(info.max_frame),
            };
            self.show_link_status(ci, ls);
            if info.state == State::DisconnectRequest
                && self.conns[ci].status == ConnStatus::Connected
            {
                self.with_conn(ci, |c, cx| c.set_status(ConnStatus::Disconnecting, &mut cx.out));
            }
            // first disconnect level: when everything has gone
            if self.conns[ci].disc_level == DiscLevel::End && self.conns[ci].idle() {
                if let Some(f) = self.ports[i].frame() {
                    f.engine.disconnect(h, false);
                }
                self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
            }
            ci += 1;
        }
    }

    /// Reports the link status of a connection if it has changed.
    fn show_link_status(&mut self, ci: usize, ls: LinkStatus) {
        let c = &mut self.conns[ci];
        if c.link != Some(ls) {
            c.link = Some(ls);
            let channel = c.channel;
            self.events.push(Event::LinkStatus { channel, status: ls });
        }
    }

    /// One round of a link port: protocols, data to the device as far as the link takes it,
    /// the disconnect after the data, connects the device does not answer.
    fn link_round(&mut self, i: usize) {
        let no = self.ports[i].no;
        let now = Instant::now();
        let expired: Vec<usize> = match self.ports[i].link() {
            Some(l) => {
                let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut l.pending)
                    .into_iter()
                    .partition(|p| now > p.deadline + LINK_ANSWER_GRACE);
                l.pending = keep;
                gone.into_iter().map(|p| p.channel).collect()
            }
            None => return,
        };
        for ch in expired {
            if let Some(ci) = self
                .conns
                .iter()
                .position(|c| c.port == no && c.handle == NO_HANDLE && c.channel == ch)
            {
                self.drop_pending_connection(ci, ConnectError::DeviceTimeout);
            }
        }

        let mut ci = 0;
        while ci < self.conns.len() {
            let c = &self.conns[ci];
            if c.port != no || c.handle == NO_HANDLE {
                ci += 1;
                continue;
            }
            if c.protocol.is_some() {
                self.with_conn(ci, |c, cx| c.poll_protocol(cx));
            }
            if self.conns[ci].watcher_busy() {
                self.with_conn(ci, |c, cx| c.poll_watcher(cx));
            }
            let Core { ports, conns, .. } = self;
            let (Some(l), c) = (ports[i].link(), &mut conns[ci]) else {
                return;
            };
            let up = matches!(c.status, ConnStatus::Connected | ConnStatus::Disconnecting);
            let handle = c.handle as u16;
            let mut sent = false;
            while up && c.unack < TX_LIMIT {
                let Some(d) = c.device_queue.pop_front() else {
                    break;
                };
                if !l.command(HostmodeCommand::Send { handle, data: d }) {
                    break;
                }
                c.link_sent += 1;
                c.unack = c.link_unack + c.link_sent;
                sent = true;
            }
            if sent && let Some(ls) = c.link {
                let ls = LinkStatus { unack: c.unack + c.device_queue.len(), ..ls };
                self.show_link_status(ci, ls);
            }
            // first disconnect level: when everything has gone
            if self.conns[ci].disc_level == DiscLevel::End && self.conns[ci].idle() {
                if let Some(l) = self.ports[i].link() {
                    l.command(HostmodeCommand::Disconnect { handle, level: LinkDisc::End });
                }
                self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
            }
            ci += 1;
        }
    }

    /// A monitored frame into channel 0.
    fn monitor_line(&mut self, m: mon::MonitorLine) {
        let dos = self.channels[0].show_dos;
        let mut out = self.out(0);
        let kind = if m.sent { OutputKind::MonitorTx } else { OutputKind::MonitorRx };
        out.write(kind, &format!("{}\n", m.header));
        if !m.text.is_empty() {
            let mut t = m.text;
            t.push(b'\r');
            out.write_bytes(OutputKind::MonitorText, &t, dos);
        }
    }

    /// An event of an AX.25 engine.
    fn engine_event(&mut self, pi: usize, e: ax25::Event) {
        let port = self.ports[pi].no;
        match e.kind {
            EventKind::Monitor { frame, sent } => {
                let device = self.device_number(port);
                if let Some(m) = mon::format(&frame, sent, device, self.settings.monitor) {
                    self.monitor_line(m);
                }
            }
            EventKind::Data(d) => {
                if let Some(ci) = self.conn_index(port, e.handle) {
                    self.with_conn(ci, |c, cx| c.receive(&d, cx));
                }
            }
            EventKind::Incoming => self.incoming(pi, e.handle, &e.my_call, &e.path, false),
            EventKind::Connected => {
                if let Some(ci) = self.conn_index(port, e.handle)
                    && self.conns[ci].status == ConnStatus::Connecting
                {
                    self.with_conn(ci, |c, cx| c.established(false, cx));
                }
            }
            EventKind::Disconnected(r) => {
                if let Some(ci) = self.conn_index(port, e.handle) {
                    let reason = match r {
                        Reason::Normal => DisconnectReason::Normal,
                        Reason::Busy => DisconnectReason::Busy,
                        Reason::LinkFailure => DisconnectReason::LinkFailure,
                    };
                    self.end_connection(ci, reason);
                }
            }
            EventKind::LinkReset { .. } => {
                if let Some(ci) = self.conn_index(port, e.handle) {
                    self.end_connection(ci, DisconnectReason::Normal);
                }
                self.incoming(pi, e.handle, &e.my_call, &e.path, true);
            }
            EventKind::FrameReject { frmr, .. } => {
                if let Some(ci) = self.conn_index(port, e.handle) {
                    let t = i18n::tr!(i18n::hostmode::FRAME_REJECT, format_frmr(&frmr));
                    self.with_conn(ci, |_, cx| cx.out.prompt(&t));
                }
            }
            EventKind::ConnectRequest => {}
        }
    }

    /// An event of a link device (hostmode, FlexNet).
    fn link_event(&mut self, pi: usize, e: HostmodeEvent) {
        let port = self.ports[pi].no;
        let running = self.ports[pi].running;
        let conn = |core: &Core, handle: u16| core.conn_index(port, u32::from(handle));
        match e {
            HostmodeEvent::Device(DeviceEvent::Status { status, text }) => {
                let status = device_status(status);
                let text = if text.is_empty() {
                    status.text().to_string()
                } else {
                    format!("{} - {text}", status.text())
                };
                let info = self.ports[pi].info.clone();
                self.events.push(Event::PortStatus { port, status, text, info });
            }
            HostmodeEvent::Device(DeviceEvent::Opened { radio_name, radio_id }) => {
                self.ports[pi].info =
                    Some(PortInfo { name: radio_name, id: radio_id, ready_text: String::new() });
            }
            HostmodeEvent::Device(DeviceEvent::Closed) => {
                // the device has ended by itself (after an error): what is left of its links
                if running {
                    if let Some(l) = self.ports[pi].link() {
                        l.device = None;
                    }
                    self.stop_port(pi, false, None, false);
                }
            }
            // diagnostics (e.g. why a port could not be opened) go to stderr
            HostmodeEvent::Device(DeviceEvent::Debug(t)) => {
                eprintln!("port {}: {t}", self.ports[pi].no);
            }
            HostmodeEvent::Device(DeviceEvent::Frame(_)) => {}
            _ if !running => {}
            HostmodeEvent::Info { device_name, version, ports, pactor_channel } => {
                if let Some(l) = self.ports[pi].link() {
                    l.radio = ports.clone();
                    l.pactor = pactor_channel;
                }
                self.events.push(Event::RadioPorts { port, device_name, version, ports });
            }
            HostmodeEvent::ConnectResult { request, result } => {
                self.link_connect_result(pi, request, result)
            }
            HostmodeEvent::Connected { handle, path: _ } => {
                if let Some(ci) = conn(self, handle)
                    && self.conns[ci].status == ConnStatus::Connecting
                {
                    self.with_conn(ci, |c, cx| c.established(false, cx));
                }
            }
            HostmodeEvent::Incoming { handle, path, my_call, connect_text } => {
                self.link_incoming(pi, handle, &path, &my_call, connect_text)
            }
            HostmodeEvent::Disconnected { handle, reason, path } => {
                if let Some(ci) = conn(self, handle) {
                    if let Some(p) = path {
                        self.conns[ci].set_path(&p);
                    }
                    self.end_connection(ci, disconnect_reason(reason));
                }
            }
            HostmodeEvent::FrameReject { handle, text } => {
                if let Some(ci) = conn(self, handle) {
                    let t = i18n::tr!(i18n::hostmode::FRAME_REJECT, text.trim());
                    self.with_conn(ci, |_, cx| cx.out.prompt(&t));
                }
            }
            HostmodeEvent::Data { handle, data } => {
                if let Some(ci) = conn(self, handle) {
                    self.with_conn(ci, |c, cx| c.receive(&data, cx));
                }
            }
            HostmodeEvent::ReceiveIdle { handle } => {
                if let Some(ci) = conn(self, handle) {
                    self.conns[ci].remote_possible = true;
                }
            }
            HostmodeEvent::LinkStatus { handle, status } => {
                if let Some(ci) = conn(self, handle) {
                    let c = &mut self.conns[ci];
                    c.link_unack = status.unack;
                    c.link_sent = 0;
                    c.unack = status.unack;
                    let ls = LinkStatus {
                        state: status.ax25_state,
                        unack: status.unack + c.device_queue.len(),
                        tries: status.tries,
                        frack: status.frack,
                        max_frame: status.max_frame,
                    };
                    self.show_link_status(ci, ls);
                    // the device tears the link down (FlexNet): show it in the channel
                    if status.disconnecting && self.conns[ci].status > ConnStatus::Disconnecting {
                        self.with_conn(ci, |c, cx| {
                            c.set_status(ConnStatus::Disconnecting, &mut cx.out)
                        });
                    }
                }
            }
            HostmodeEvent::Monitor(m) => {
                let device = self.device_number(port);
                if let Some(m) = mon::format_link(&m, device, self.settings.monitor) {
                    self.monitor_line(m);
                }
            }
            HostmodeEvent::LocalMonitor { title, text } => {
                let t = format!("\n{title}\n{}\n", text.replace("\r\n", "\n").replace('\r', "\n"));
                self.out(0).write(OutputKind::MonitorLocal, &t);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // End

    /// Frame port: the links in information transfer leave layer 2 without
    /// DISC. Link port: the TNC or kernel keeps the links, the
    /// data still waiting goes to the device first.
    fn save_links(&mut self, pi: usize) -> Vec<SavedLink> {
        let no = self.ports[pi].no;
        let mut kept = Vec::new();
        let mut ci = 0;
        while ci < self.conns.len() {
            let c = &mut self.conns[ci];
            if c.port != no || c.status != ConnStatus::Connected || c.handle == NO_HANDLE {
                ci += 1;
                continue;
            }
            let l2 = match &mut self.ports[pi].transport {
                Transport::Frame(f) => {
                    let e = &mut f.engine;
                    while let Some(d) = c.device_queue.front() {
                        if !e.send_data(c.handle, d) {
                            break;
                        }
                        c.device_queue.pop_front();
                    }
                    let Some(l2) = e.export_link(c.handle) else {
                        ci += 1;
                        continue;
                    };
                    e.forget(c.handle);
                    l2
                }
                Transport::Link(l) => {
                    let handle = c.handle as u16;
                    while let Some(data) = c.device_queue.pop_front() {
                        l.command(HostmodeCommand::Send { handle, data });
                    }
                    Vec::new()
                }
            };
            let c = self.conns.remove(ci);
            self.channels[c.channel].used = false;
            kept.push(SavedLink {
                port: no,
                handle: c.handle,
                l2,
                my_call: c.my_call.clone(),
                path: c.path(),
                real_path: c.real_path.clone(),
                outgoing: c.outgoing,
                history: c.history.clone(),
                channel: c.channel,
                station_type: c.station_type,
                local_echo: c.local_echo,
                bin_mode: c.bin_mode,
            });
        }
        kept
    }

    fn shutdown(&mut self, keep_links: bool) {
        self.quit = true;
        let mut kept = Vec::new();
        for i in 0..self.ports.len() {
            if !self.ports[i].running {
                continue;
            }
            if keep_links {
                kept.extend(self.save_links(i));
            }
            self.stop_port(i, true, None, keep_links);
            if let Some(f) = self.ports[i].frame() {
                f.transport.close();
            }
        }
        if keep_links {
            self.events.push(Event::LinksSaved(kept));
        }
    }
}
