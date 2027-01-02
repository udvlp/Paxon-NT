//! The core: the ports with their link layers, the connections and the channels.
//!
//! [`Core`] has no thread and reads no clock. Whoever drives it hands it what happened
//! ([`Core::handle`]: commands, frames from the ports, events of the link devices) together
//! with the time, lets it work ([`Core::poll`], which says when it wants to be called again at
//! the latest) and takes what the UI needs as events ([`Core::drain_events`]). The program
//! drives it from one thread ([`thread`]) that waits for one thing only, the input channel
//! with the time of the next timer as timeout; tests drive it step by step on a virtual clock
//! ([`crate::testing`]). Nothing in it waits for the UI, so device and connection work cannot
//! deadlock against the UI.
//!
//! Nor does it wait for a device: ports are opened and closed by the [`Worker`], one after the
//! other in a thread of its own. A frame port comes back opened as [`Input::PortOpened`], the
//! device of a link port as [`Input::LinkOpened`]. Until then the port shows `Init`; commands
//! that need the open port wait for it ([`Core::held`], or queued in the
//! [`DeviceLayer`]), and with them the commands that follow, so that the order of the commands
//! stays.
//!
//! Connections do not know their transport: a port has a link layer ([`crate::link`]) that
//! sets up, feeds and ends its links, the engine of the core for a frame port, the device for
//! a link port. The parts: [`commands`] runs the commands, [`ports`] adds, opens and ends
//! ports and runs their rounds, [`connect`] sets connections up and down and takes the events
//! of the links, [`node`] connects the node with its links on the frame ports, [`programs`] serves
//! other programs, [`program_links`] has their connections, [`persist`] keeps links across the end of the program,
//! [`lend`] has the ports lent to another Paxon.

mod beacon;
mod commands;
mod connect;
mod lend;
mod logins;
mod node;
mod node_attach;
mod node_keep;
mod node_lines;
mod node_mail;
mod node_ports;
mod node_remote;
mod node_state;
mod node_tcp;
mod old_stations;
mod persist;
mod ping;
mod port_check;
mod ports;
mod program_links;
mod programs;
mod radio;
mod same_channel;
mod thread;
mod transmitter;

pub use node::NODE_RADIO_ID;
pub use node_lines::{NodeLine, beacon_of_line, node_lines, rename_port};
pub use old_stations::OldStation;
pub use programs::connects_to;
pub use thread::{CoreHandle, CoreLink, Events, LinkState, Waker};

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use devices::hostmode::{LinkDevice, LinkEvent};

use crate::api::Subscription;
use crate::api::{
    Calibration, ChannelNo, Command, Console, Event, Hardware, HeardFrame, LinkHandle, LoanEvent,
    MAX_CHANNELS, MIN_CHANNELS, OutputKind, RadioState, RawFrame, SavedLink, Settings, SignalStats,
    Waterfall,
};
use crate::channel::{Channel, Out};
use crate::clock::Now;
use crate::connection::{Connection, Ctx};
use crate::device::DeviceFactory;
use crate::ext::Extensions;
use crate::heard::HeardList;
use crate::ids::PortId;
use crate::journal::{self, Journal, JournalFolder};
use crate::link::{DeviceLayer, FrameLayer, LinkLayer, NodeLayer, NodeSide, Time};
use crate::port::{DeviceStatus, Port, PortError, PortInfo};
use crate::recent::RecentFrames;
use crate::state::State;
use crate::worker::Worker;

/// Inputs handled in one go at most before the ports run and the events go out.
const INPUT_BATCH: usize = 64;
/// Longest time between two calls of [`Core::poll`] without a timer.
const MAX_WAIT: Duration = Duration::from_secs(1);
/// How often a connection that waits to disconnect looks at its queues.
const DISC_CHECK: Duration = Duration::from_millis(500);

/// Blocks of received data a channel may have waiting for the UI before its link reports
/// busy (Paxon's `RxLimit`): the receive flow control.
pub(crate) const RX_LIMIT: usize = 32;

/// Received data handed to the UI and not yet taken, per channel: [`Core::drain_events`] counts
/// what goes out, the driver what the UI takes ([`Backlog::taken`]). A frame port gives a link
/// as much room as its channel has left below [`RX_LIMIT`]; without room it goes into own busy
/// (RNR) until the UI has taken the data. Shared by the core and the UI's handle.
#[derive(Default)]
pub(crate) struct Backlog(Mutex<HashMap<ChannelNo, usize>>);

impl Backlog {
    fn received(e: &Event) -> Option<ChannelNo> {
        match e {
            Event::Output { channel, kind: OutputKind::Received, .. } => channel.channel(),
            _ => None,
        }
    }

    fn count(&self, events: &[Event], add: bool) -> bool {
        let mut m = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut was_full = false;
        for ch in events.iter().filter_map(Backlog::received) {
            let n = m.entry(ch).or_default();
            was_full |= *n >= RX_LIMIT;
            *n = if add { *n + 1 } else { n.saturating_sub(1) };
        }
        m.retain(|_, n| *n > 0);
        was_full
    }

    /// The UI has taken `events`. True if a channel had no room before: its link wants a round
    /// to go on.
    pub(crate) fn taken(&self, events: &[Event]) -> bool {
        self.count(events, false)
    }

    /// Blocks of channel `channel` waiting for the UI.
    fn waiting(&self, channel: ChannelNo) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(&channel).copied().unwrap_or(0)
    }
}

/// What reaches the core.
// (AddPort of the node is the largest, and rare)
#[allow(clippy::large_enum_variant)]
pub(crate) enum Input {
    Command(Command),
    /// [`CoreLink::devices_written`].
    Devices(Vec<(PortId, config::DeviceKind)>),
    /// [`CoreLink::programs_written`].
    Programs(config::Programs),
    /// [`CoreLink::lent_written`].
    Lent(Vec<PortId>),
    /// [`CoreLink::disabled_written`].
    Disabled(Vec<(u32, config::DeviceKind)>),
    /// Of a server for other programs.
    Program(programs::ProgramEvent),
    /// The UI has taken received data a link waited for ([`Backlog::taken`]).
    Wake,
    Frame {
        port: PortId,
        generation: u64,
        frame: Vec<u8>,
    },
    /// [`PortSink::waiting`].
    Waiting {
        port: PortId,
        generation: u64,
        on: bool,
    },
    /// [`PortSink::frames_out`].
    FramesOut {
        port: PortId,
        generation: u64,
        what: devices::FramesOut,
    },
    /// [`PortSink::signal`].
    Signal {
        port: PortId,
        generation: u64,
        stats: SignalStats,
    },
    /// [`PortSink::waterfall`].
    Waterfall {
        port: PortId,
        generation: u64,
        lines: Waterfall,
    },
    /// [`PortSink::heard`].
    Heard {
        port: PortId,
        generation: u64,
        frame: HeardFrame,
    },
    /// [`PortSink::radio`].
    Radio {
        port: PortId,
        generation: u64,
        state: RadioState,
    },
    /// [`PortSink::login`].
    Login {
        port: PortId,
        generation: u64,
        call: ax25::Callsign,
        on: bool,
    },
    /// [`PortSink::calibration`].
    Calibration {
        port: PortId,
        generation: u64,
        calibration: Calibration,
    },
    PortStatus {
        port: PortId,
        generation: u64,
        status: DeviceStatus,
        detail: String,
    },
    PortFailed {
        port: PortId,
        generation: u64,
        text: String,
    },
    /// The transport has gone and opens itself again ([`PortSink::lost`]).
    PortLost {
        port: PortId,
        generation: u64,
        text: String,
    },
    /// An event of a link device.
    Link {
        port: PortId,
        generation: u64,
        event: LinkEvent,
    },
    /// Of a link of the node over TCP.
    NodeTcp {
        line: std::sync::Arc<node_tcp::Line>,
        event: node_tcp::TcpEvent,
    },
    /// What the store of the node's mailbox has done.
    NodeMail {
        generation: u64,
        done: ::node::mailbox::Done,
    },
    /// From the worker: the transport of a frame port, opened or not.
    PortOpened {
        port: PortId,
        generation: u64,
        transport: Box<dyn Port>,
        result: Result<PortInfo, PortError>,
    },
    /// From the worker: the started device of a link port.
    LinkOpened {
        port: PortId,
        generation: u64,
        device: Box<dyn LinkDevice>,
    },
    /// From the worker: the devices of the computer ([`Command::ListHardware`]).
    Hardware(crate::api::RequestId, Hardware),
    /// From the worker: its serial ports ([`Command::SerialPorts`]).
    SerialPorts(crate::api::RequestId, Vec<String>),
    /// ... for the sysop of the node on this link.
    NodeSerialPorts(::node::LinkId, Vec<String>),
    /// From the worker: the protocols that send a file ([`Command::SendFile`]) on the
    /// connection `serial`.
    FilesReady {
        serial: u64,
        result: Result<Vec<Box<dyn crate::Protocol>>, String>,
    },
}

impl Input {
    /// The port and generation of what a frame port reports.
    fn of_frame_port(&self) -> Option<(PortId, u64)> {
        match self {
            Input::Frame { port, generation, .. }
            | Input::Waiting { port, generation, .. }
            | Input::FramesOut { port, generation, .. }
            | Input::Signal { port, generation, .. }
            | Input::Radio { port, generation, .. }
            | Input::Login { port, generation, .. }
            | Input::Heard { port, generation, .. }
            | Input::Calibration { port, generation, .. }
            | Input::PortStatus { port, generation, .. }
            | Input::PortFailed { port, generation, .. }
            | Input::PortLost { port, generation, .. } => Some((*port, *generation)),
            _ => None,
        }
    }
}

/// A frame port in the hands of the worker.
struct Opening {
    /// Set when the port is no longer wanted: the worker does not open it any more.
    cancel: Arc<AtomicBool>,
    /// The links kept at the last end of the program: they continue once the port is open.
    saved: Vec<SavedLink>,
    /// What the port has reported so far (it reports from its own threads as soon as it
    /// opens), in order.
    early: Vec<Input>,
}

/// The link layer of a port.
enum Layer {
    Frame(Box<FrameLayer>),
    Device(DeviceLayer),
    Node(NodeLayer),
}

impl Layer {
    fn get(&mut self) -> &mut dyn LinkLayer {
        match self {
            Layer::Frame(f) => f.as_mut(),
            Layer::Device(d) => d,
            Layer::Node(n) => n,
        }
    }

    fn get_ref(&self) -> &dyn LinkLayer {
        match self {
            Layer::Frame(f) => f.as_ref(),
            Layer::Device(d) => d,
            Layer::Node(n) => n,
        }
    }
}

/// The lines of the spectrum kept of each soundmodem, for a window that opens: half a minute.
const WATERFALL_KEPT: usize = 300;

struct PortEntry {
    no: PortId,
    generation: u64,
    running: bool,
    /// Its state as told last, and since when (ms).
    status: (DeviceStatus, u64),
    /// A frame port whose transport has gone and opens itself again: not running, its
    /// transport kept, until the transport reports ready again.
    lost: bool,
    /// How its modem receives, as it said last while the port runs (the soundmodem).
    signal: Option<SignalStats>,
    /// The last lines of its spectrum.
    waterfall: Option<Waterfall>,
    /// What the check of the port goes by.
    watch: port_check::Watch,
    /// How its transceiver stands, as it said last while the port runs (the PR430).
    radio: Option<RadioState>,
    /// The stations logged in, where they have to (the user access over AXUDP).
    logins: BTreeSet<ax25::Callsign>,
    info: Option<PortInfo>,
    /// A frame port the worker opens.
    opening: Option<Opening>,
    /// The saved links of a frame port whose transport was not there when it was opened, and
    /// until when they wait for it.
    waiting: Option<(Vec<SavedLink>, Instant)>,
    layer: Layer,
}

impl PortEntry {
    /// A port just added at `now` (ms): not running yet.
    fn new(no: PortId, generation: u64, now: u64, layer: Layer) -> PortEntry {
        PortEntry {
            no,
            generation,
            running: false,
            status: (DeviceStatus::Init, now),
            lost: false,
            signal: None,
            waterfall: None,
            watch: Default::default(),
            radio: None,
            logins: BTreeSet::new(),
            info: None,
            opening: None,
            waiting: None,
            layer,
        }
    }

    fn frame(&mut self) -> Option<&mut FrameLayer> {
        match &mut self.layer {
            Layer::Frame(f) => Some(f),
            Layer::Device(_) | Layer::Node(_) => None,
        }
    }

    fn device(&mut self) -> Option<&mut DeviceLayer> {
        match &mut self.layer {
            Layer::Device(d) => Some(d),
            Layer::Frame(_) | Layer::Node(_) => None,
        }
    }

    /// The port as the node sees it, if it can work there.
    fn node_side(&mut self) -> Option<&mut dyn NodeSide> {
        match &mut self.layer {
            Layer::Frame(f) => Some(f.as_mut()),
            Layer::Node(n) => Some(n),
            Layer::Device(d) => Some(d),
        }
    }

    fn layer(&mut self) -> &mut dyn LinkLayer {
        self.layer.get()
    }
}

pub(crate) struct Core {
    settings: Settings,
    ext: Arc<dyn Extensions>,
    /// Builds the devices of [`Command::AddPort`].
    devices: Arc<dyn DeviceFactory>,
    /// The sending end of the queue of inputs, for the ports and the worker: what they report
    /// comes back through [`Core::handle`].
    input_tx: Sender<Input>,
    ports: Vec<PortEntry>,
    /// The number the monitor shows for a port (`Command::DeviceNumbers`).
    device_numbers: BTreeMap<PortId, u32>,
    channels: Vec<Channel>,
    conns: Vec<Connection>,
    /// The serial number of the last connection taken in ([`Connection::serial`]).
    serial: u64,
    events: Vec<Event>,
    /// The time of the first call: the engines count their ms from here.
    start: Instant,
    /// The time of the call that is being handled.
    now: Now,
    generation: u64,
    quit: bool,
    /// The station database is to be written (`Extensions::save`): in the first round and
    /// after a change.
    save_due: bool,
    /// Opens and closes the ports.
    worker: Worker,
    /// Commands waiting for a frame port that is opened, and all that came after them.
    held: VecDeque<Command>,
    backlog: Arc<Backlog>,
    /// The journal of each console, by channel.
    journals: Vec<Journal>,
    /// The events the journals have taken ([`Core::feed`]).
    journal_fed: usize,
    /// Where the journals are kept; None: in memory only.
    journal_folder: Option<JournalFolder>,
    /// The state as the events have told it, for [`Command::Snapshot`].
    state: State,
    /// Counts the changes of the settings.
    revision: u64,
    /// The consoles whose output goes out ([`Command::Subscribe`]).
    subscription: Subscription,
    heard: HeardList,
    /// How frames of this round came in: for the list once the ports have worked, which puts
    /// their stations there.
    signals: Vec<(PortId, HeardFrame)>,
    recent: RecentFrames,
    beacons: beacon::Beacons,
    /// The node on the frame ports, if there is one.
    node: Option<node::NodeHost>,
    /// The devices as they run, but for the node: as [`Command::AddPort`] named them, with what
    /// has changed in their settings since ([`CoreLink::devices_written`]).
    kinds: BTreeMap<PortId, config::DeviceKind>,
    /// What a sysop of the node has changed and not kept yet, ...
    trial: node_remote::Trial,
    /// ... and the devices that are to start anew with other settings, and when (ms); None: that
    /// are to go.
    reopen: Vec<(u64, PortId, Option<config::DeviceKind>)>,
    /// The devices of the settings that are switched off, with their places
    /// ([`CoreLink::disabled_written`]).
    disabled: Vec<(u32, config::DeviceKind)>,
    /// The transmitters several ports share.
    transmitters: Vec<transmitter::Transmitter>,
    /// The servers for other programs.
    programs: programs::Programs,
    /// The ports lent to another Paxon.
    lending: lend::Lending,
    /// The transceivers that are tuned.
    radios: radio::Radios,
    /// The stations that take no SABME.
    old_stations: old_stations::OldStations,
    /// The TEST frames that wait for their answers.
    pings: ping::Pings,
    /// The ports that hear the same channel.
    same_channel: same_channel::SameChannel,
}

impl Core {
    /// A core at the time `now`. What the ports and the `worker` report is sent to `input_tx`;
    /// the driver hands it on to [`Core::handle`]. The first event tells the channels.
    pub fn new(
        settings: Settings,
        ext: Arc<dyn Extensions>,
        devices: Arc<dyn DeviceFactory>,
        input_tx: Sender<Input>,
        worker: Worker,
        now: Now,
    ) -> Core {
        let n = settings.channels.clamp(MIN_CHANNELS, MAX_CHANNELS);
        let mut events = vec![Event::Channels { count: n }];
        let stations = ext.stations();
        if !stations.is_empty() {
            events.push(Event::Stations { stations });
        }
        let journals = (0..=n).map(|_| Journal::new(settings.console_rows)).collect();
        let heard = HeardList::new(now);
        ext.heard_list(heard.clone());
        let beacons = beacon::Beacons::new(ext.kept_beacons(), now.at);
        let old_stations = old_stations::OldStations::new(ext.kept_old_stations());
        Core {
            settings,
            ext,
            devices,
            input_tx,
            ports: Vec::new(),
            device_numbers: BTreeMap::new(),
            channels: Console::up_to(n).map(Channel::new).collect(),
            conns: Vec::new(),
            serial: 0,
            events,
            start: now.at,
            now,
            generation: 0,
            quit: false,
            save_due: true,
            worker,
            held: VecDeque::new(),
            backlog: Arc::default(),
            journals,
            journal_fed: 0,
            journal_folder: None,
            state: State::new(n),
            revision: 0,
            // all, the monitor too, until its window tells otherwise
            subscription: Subscription { channels: None, monitor: true },
            heard,
            signals: Vec::new(),
            recent: RecentFrames::default(),
            beacons,
            node: None,
            kinds: BTreeMap::new(),
            trial: node_remote::Trial::default(),
            reopen: Vec::new(),
            disabled: Vec::new(),
            transmitters: Vec::new(),
            programs: programs::Programs::default(),
            lending: lend::Lending::default(),
            radios: radio::Radios::default(),
            pings: ping::Pings::default(),
            same_channel: Default::default(),
            old_stations,
        }
    }

    /// Keeps the journals in files in `folder` from now on, taking over what is there (and
    /// the console buffers of earlier versions); the files of channels no longer there are
    /// removed.
    pub fn open_journals(&mut self, folder: JournalFolder) {
        let first = !folder.dir.exists();
        let rows = self.settings.console_rows;
        self.journals = (self.channels.iter())
            .map(|ch| Journal::open(ch.no.index(), rows, &folder, first))
            .collect();
        // the last line may be open still (the prompt of a node)
        for (ch, j) in self.channels.iter_mut().zip(&self.journals) {
            ch.at_line_start = j.at_line_start();
        }
        journal::remove_above(&folder.dir, self.channels.len() - 1);
        self.journal_folder = Some(folder);
        self.journal_errors();
    }

    /// The journal of a new channel.
    fn new_journal(&self, console: Console) -> Journal {
        let rows = self.settings.console_rows;
        match &self.journal_folder {
            Some(f) => Journal::open(console.index(), rows, f, false),
            None => Journal::new(rows),
        }
    }

    /// The journals and the state take the events since the last time.
    fn feed(&mut self) {
        let time = self.now.utc.as_second();
        for e in &self.events[self.journal_fed..] {
            self.state.take(e);
            let ch = match e {
                Event::Output { channel, .. }
                | Event::LineMark { channel, .. }
                | Event::BoxListLine { channel } => *channel,
                _ => continue,
            };
            if let Some(j) = self.journals.get_mut(ch.index()) {
                j.take(e, time);
            }
        }
        self.journal_fed = self.events.len();
    }

    /// The files of the journals that could not be made are told (to be logged).
    fn journal_errors(&mut self) {
        let errors: Vec<String> =
            self.journals.iter_mut().filter_map(Journal::take_error).collect();
        self.events.extend(errors.into_iter().map(|text| Event::LogError { text }));
    }

    /// The count of received data waiting for the UI; the driver tells it what the UI takes.
    pub fn backlog(&self) -> Arc<Backlog> {
        self.backlog.clone()
    }

    /// Takes one input at the time `now`. The ports do not run yet: [`Core::poll`] follows.
    pub fn handle(&mut self, input: Input, now: Now) {
        self.now = now;
        // (the time since the last round is none of what the input begins, a DISC for one)
        let ms = self.time().ms;
        for p in self.ports.iter_mut().filter(|p| p.running) {
            if let Some(f) = p.frame() {
                f.engine.tick(ms);
            }
        }
        self.input(input);
    }

    /// Takes `first` and the inputs waiting in `rx`, [`INPUT_BATCH`] at most: under a flood of
    /// frames the ports still get their rounds and the UI its events. The end of the program
    /// ends the batch. Returns the number of inputs taken.
    pub fn handle_waiting(
        &mut self,
        first: Option<Input>,
        rx: &Receiver<Input>,
        now: Now,
    ) -> usize {
        let mut n = 0;
        let mut next = first;
        while n < INPUT_BATCH && !self.quit {
            let Some(i) = next.take().or_else(|| rx.try_recv().ok()) else {
                break;
            };
            self.handle(i, now);
            n += 1;
        }
        n
    }

    /// Lets the ports work at the time `now`: timers, data to send, frames out, the events of
    /// the links. Returns when it is to be called again at the latest (sooner whenever an
    /// input has been handled).
    pub fn poll(&mut self, now: Now) -> Instant {
        self.now = now;
        if !self.quit {
            self.run_programs();
            self.run_beacons();
            self.run_lending();
            self.run_old_stations();
            for ci in 0..self.conns.len() {
                self.with_conn(ci, |c, cx| c.keep_in_convers(cx));
            }
            self.run_ports();
            self.answer_programs();
            self.run_radios();
            self.run_pings();
            self.tell_borrowers();
        }
        for (port, frame) in self.signals.drain(..) {
            self.heard.signal(port, &frame);
        }
        let changes = self.ext.station_changes();
        if !changes.is_empty() {
            self.save_due = true;
            for ci in 0..self.conns.len() {
                if self.conns[ci].status == crate::ConnStatus::Connected {
                    self.with_conn(ci, |c, cx| c.stations_changed(cx));
                }
            }
        }
        for (call, station) in changes {
            self.events.push(Event::Station { call, station });
        }
        if std::mem::take(&mut self.save_due) {
            self.save(false);
        }
        now.at + self.next_wait()
    }

    /// The events for the UI since the last call, oldest first.
    /// The received data among them counts as waiting for the UI ([`Backlog`]).
    /// The extensions see every channel state on its way out ([`Extensions::channel_changed`]).
    pub fn drain_events(&mut self) -> impl Iterator<Item = Event> + '_ {
        for e in &self.events {
            if let Event::Channel { info } = e {
                self.ext.channel_changed(info);
            }
        }
        self.feed();
        for j in &mut self.journals {
            j.save();
        }
        self.journal_errors();
        self.journal_fed = 0;
        // (the journals take what is not subscribed as well)
        let sub = &self.subscription;
        self.events.retain(|e| sub.wants(e));
        self.backlog.count(&self.events, true);
        self.events.drain(..)
    }

    /// The end of the program has been asked for ([`Command::Shutdown`]): no more inputs, no
    /// more [`Core::poll`]; [`Core::finish`] is left.
    pub fn quit(&self) -> bool {
        self.quit
    }

    /// The end: waits for the ports to be closed; one whose open came through only now (it
    /// waits in `rx`) is closed as well. The last event is [`Event::Stopped`].
    pub fn finish(&mut self, rx: &Receiver<Input>, now: Now) {
        self.now = now;
        self.programs.end();
        self.worker.finish();
        let late: Vec<Input> = rx
            .try_iter()
            .filter(|i| matches!(i, Input::PortOpened { .. } | Input::LinkOpened { .. }))
            .collect();
        for i in late {
            self.input(i);
        }
        self.worker.finish();
        // the changes of the last round included
        for (call, station) in self.ext.station_changes() {
            self.events.push(Event::Station { call, station });
        }
        self.save(true);
        self.feed();
        for j in &mut self.journals {
            j.flush();
        }
        self.events.push(Event::Stopped { restart: false });
    }

    /// Writes the station database ([`Extensions::save`]); a failure is told.
    fn save(&mut self, end: bool) {
        if let Err(e) = self.ext.save(end) {
            self.events.push(Event::StationsNotSaved { error: e });
        }
    }

    /// The worker that opens and closes the ports (a driver without threads runs its jobs).
    pub fn worker(&mut self) -> &mut Worker {
        &mut self.worker
    }

    /// The time of the call for the link layers.
    fn time(&self) -> Time {
        let ms = self.now.at.saturating_duration_since(self.start).as_millis() as u64;
        Time { at: self.now.at, ms }
    }

    /// The time until the next timer, [`MAX_WAIT`] at most.
    fn next_wait(&self) -> Duration {
        let now = self.time();
        let mut d = MAX_WAIT;
        for p in self.ports.iter().filter(|p| p.running) {
            if let Some(t) = p.layer.get_ref().next_timer(now) {
                d = d.min(t);
            }
        }
        if let Some(t) = self.node_timer(now) {
            d = d.min(t);
        }
        if let Some(t) = self.transmitter_timer(now) {
            d = d.min(t);
        }
        if let Some(t) = self.answer_timer() {
            d = d.min(t);
        }
        let timers = [
            self.beacon_timer(),
            self.programs.again(),
            self.lending.timer(now.at),
            self.radios.timer(),
            self.pings.timer(),
        ];
        for t in timers.into_iter().flatten() {
            d = d.min(t.saturating_duration_since(now.at));
        }
        for c in &self.conns {
            if c.disc.ending() {
                d = d.min(DISC_CHECK);
            }
            for t in [c.wake, c.watcher_wake, c.convers_wake].into_iter().flatten() {
                d = d.min(t.saturating_duration_since(now.at));
            }
        }
        d
    }

    /// The number of the device of port `no` as the monitor shows it: the one the node's
    /// settings give it, else its place.
    fn device_number(&self, no: PortId) -> u32 {
        let port = self.port_index(no).map(|i| &self.ports[i]);
        // (a device with layer 2 of its own has the number of its first radio port)
        match port.and_then(Core::first_radio) {
            Some(radio) => self.number_of(no, Some(&radio)),
            None => self.number_of(no, port.and_then(|p| p.info.as_ref())),
        }
    }

    /// ... with what the port tells about itself.
    fn number_of(&self, no: PortId, info: Option<&PortInfo>) -> u32 {
        let of_node =
            self.node.as_ref().and_then(|node| node.settings().port_number(&info?.node_id()));
        of_node.or_else(|| self.device_numbers.get(&no).copied()).unwrap_or(no.0)
    }

    fn port_index(&self, no: PortId) -> Option<usize> {
        self.ports.iter().position(|p| p.no == no)
    }

    /// How the modem of port `pi` receives.
    fn signal_told(&mut self, pi: usize, stats: SignalStats) {
        let port = self.ports[pi].no;
        self.signals.extend(stats.last.iter().map(|last| (port, last.clone())));
        self.tell_borrower(port, || LoanEvent::Signal { stats: stats.clone() });
        let now = self.time().ms;
        self.ports[pi].watch.signal(&stats, now);
        self.ports[pi].signal = Some(stats);
    }

    /// The port `no` of the generation `generation`.
    fn port_of(&self, no: PortId, generation: u64) -> Option<usize> {
        self.ports.iter().position(|p| p.no == no && p.generation == generation)
    }

    /// The connection of the link `link` of port `port`.
    fn conn_index(&self, port: PortId, link: LinkHandle) -> Option<usize> {
        self.conns.iter().position(|c| c.port == port && c.handle.link() == Some(link))
    }

    fn channel_conn(&self, channel: ChannelNo) -> Option<usize> {
        self.conns.iter().position(|c| c.channel == channel)
    }

    /// Calls `f` with the connection and its channel output.
    fn with_conn<R>(&mut self, ci: usize, f: impl FnOnce(&mut Connection, &mut Ctx) -> R) -> R {
        let Core { conns, channels, events, settings, ext, now, .. } = self;
        let c = &mut conns[ci];
        let mut cx = Ctx {
            out: Out { events, chan: &mut channels[c.channel.get()] },
            ext: ext.as_ref(),
            settings,
            now: *now,
        };
        f(c, &mut cx)
    }

    fn out(&mut self, console: Console) -> Out<'_> {
        Out { events: &mut self.events, chan: &mut self.channels[console.index()] }
    }

    /// The next free connection channel.
    fn next_free_channel(&self) -> Option<ChannelNo> {
        let free = |c: &&Channel| !c.used && !c.reserved;
        self.channels.iter().filter(free).find_map(|c| c.no.channel())
    }

    /// Takes a new connection into the list and its channel.
    fn add_connection(&mut self, mut c: Connection) -> usize {
        self.serial += 1;
        c.serial = self.serial;
        self.channels[c.channel.get()].used = true;
        self.conns.push(c);
        self.conns.len() - 1
    }

    // -----------------------------------------------------------------------------------------
    // Input

    fn input(&mut self, i: Input) {
        // what a port reports while it is opened follows the result of the open
        if let Some((port, generation)) = i.of_frame_port()
            && let Some(o) =
                self.port_of(port, generation).and_then(|pi| self.ports[pi].opening.as_mut())
        {
            if o.early.len() < ports::EARLY_LIMIT {
                o.early.push(i);
            }
            return;
        }
        match i {
            Input::Command(c) => self.command(c),
            Input::Devices(devices) => self.devices_written(devices),
            Input::Programs(settings) => self.set_programs(settings),
            Input::Lent(ports) => self.set_lent(&ports),
            Input::Disabled(devices) => self.disabled = devices,
            Input::Program(event) => self.program_event(event),
            // the rounds that follow give the links their room
            Input::Wake => {}
            Input::NodeTcp { line, event } => self.node_tcp(&line, event),
            Input::NodeMail { generation, done } => self.node_mail_done(generation, done),
            Input::PortOpened { port, generation, transport, result } => {
                self.port_opened(port, generation, transport, result)
            }
            Input::LinkOpened { port, generation, device } => {
                self.link_opened(port, generation, device)
            }
            Input::Hardware(request, hardware) => {
                self.events.push(Event::Hardware { request, hardware })
            }
            Input::NodeSerialPorts(link, ports) => self.serial_ports_found(link, &ports),
            Input::SerialPorts(request, ports) => {
                self.events.push(Event::SerialPorts { request, ports })
            }
            // the connection may have ended meanwhile: then the protocols go (and their
            // part files with them)
            Input::FilesReady { serial, result } => match result {
                Ok(protocols) => {
                    if let Some(ci) = self.conns.iter().position(|c| c.serial == serial)
                        && self.conns[ci].status == crate::ConnStatus::Connected
                    {
                        self.with_conn(ci, |c, cx| {
                            for p in protocols {
                                c.start_protocol(p, cx);
                            }
                        });
                    }
                }
                Err(text) => self.events.push(Event::Message { text }),
            },
            Input::Login { port, generation, call, on } => {
                if self.port_of(port, generation).is_some() {
                    self.login_told(port, call, on);
                }
            }
            Input::Frame { port, generation: _, frame } if !self.lets_in(port, &frame) => {}
            Input::Frame { port, generation, frame } => {
                let now = self.time();
                let running = |pi: &usize| self.ports[*pi].running;
                let Some(pi) = self.port_of(port, generation).filter(running) else { return };
                let takes = self.takes_frame(pi, &frame);
                if let Some(f) = self.ports[pi].frame() {
                    if takes {
                        f.input(&frame, now);
                    } else {
                        f.overhear(&frame, now);
                    }
                    self.tell_borrower(port, || LoanEvent::Frame {
                        frame: RawFrame { data: frame },
                    });
                }
            }
            Input::Waiting { port, generation, on } => {
                let now = self.time();
                if let Some(pi) = self.port_of(port, generation) {
                    self.ports[pi].watch.waiting(on, now.ms);
                    if let Some(f) = self.ports[pi].frame() {
                        f.set_waiting(on, now);
                    }
                }
            }
            Input::FramesOut { port, generation, what } => {
                let now = self.time();
                if let Some(f) =
                    self.port_of(port, generation).and_then(|pi| self.ports[pi].frame())
                {
                    f.frames_out(what, now);
                }
            }
            Input::Signal { port, generation, stats } => {
                if let Some(pi) = self.port_of(port, generation) {
                    self.signal_told(pi, stats);
                }
            }
            Input::Waterfall { port, generation, lines } => {
                if let Some(pi) = self.port_of(port, generation) {
                    let kept = self.ports[pi].waterfall.get_or_insert_default();
                    kept.add(lines, WATERFALL_KEPT);
                }
            }
            Input::Radio { port, generation, state } => {
                if let Some(pi) = self.port_of(port, generation) {
                    self.radio_told(pi, state);
                }
            }
            Input::Heard { port, generation, frame } => {
                if self.port_of(port, generation).is_some() {
                    self.tell_borrower(port, || LoanEvent::Heard { frame: frame.clone() });
                    self.signals.push((port, frame));
                }
            }
            Input::Calibration { port, generation, calibration } => {
                if let Some(pi) = self.port_of(port, generation)
                    && let Some(info) = &mut self.ports[pi].info
                    && info.calibration != calibration
                {
                    info.calibration = calibration;
                    let info = info.clone();
                    // (one that is lost tells it once it is back)
                    if self.ports[pi].running {
                        let text = info.ready_text.clone();
                        self.port_status(port, DeviceStatus::Ready, text, Some(info));
                    }
                }
            }
            Input::PortStatus { port, generation, status, detail } => {
                if let Some(pi) = self.port_of(port, generation) {
                    if status == DeviceStatus::Ready && self.ports[pi].lost {
                        self.port_back(pi);
                    }
                    let info = self.ports[pi].info.clone();
                    self.port_status(port, status, detail, info);
                }
            }
            Input::PortFailed { port, generation, text } => {
                if let Some(pi) = self
                    .port_of(port, generation)
                    .filter(|&pi| self.ports[pi].running || self.ports[pi].lost)
                {
                    self.stop_port(pi, false, Some(text), false);
                }
            }
            Input::PortLost { port, generation, text } => {
                if let Some(pi) = self.port_of(port, generation) {
                    self.port_lost(pi, text);
                }
            }
            Input::Link { port, generation, event } => {
                if let Some(pi) = self.port_of(port, generation) {
                    self.device_event(pi, event);
                }
            }
        }
    }
}
