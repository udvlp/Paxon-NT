//! The core thread: the thin shell around [`Core`] in the running program. It waits for the
//! input channel with the time of the next timer as timeout, hands the inputs and the time of
//! the system clocks to the core, and passes the events on to the UI.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvError, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{Backlog, Core, Input};
use crate::api::{Command, Event, Settings};
use crate::clock::Now;
use crate::device::DeviceFactory;
use crate::ext::Extensions;
use crate::ids::PortId;
use crate::journal::JournalFolder;
use crate::worker::Worker;

/// Called after events have been queued (e.g. to wake a winit event loop through its
/// EventLoopProxy).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The core thread goes round at least this often, also with nothing to do: who watches it
/// ([`CoreLink::last_round`]) can tell one that rests from one that hangs.
const ROUND: Duration = Duration::from_secs(30);

/// The running core: send commands, take events.
pub struct CoreHandle {
    tx: Sender<Input>,
    events: Events,
    /// When the loop of the thread last went round.
    round: Arc<Mutex<Instant>>,
    thread: Option<JoinHandle<()>>,
}

/// The events of the core as the UI takes them. Received data counts as waiting until taken
/// here: a link whose channel has too much of it waiting goes into own busy (RNR).
pub struct Events {
    rx: Receiver<Event>,
    tx: Sender<Input>,
    backlog: Arc<Backlog>,
}

impl Events {
    /// Tells the core what the UI has taken.
    fn taken(&self, events: &[Event]) {
        if self.backlog.taken(events) {
            let _ = self.tx.send(Input::Wake);
        }
    }

    fn one<E>(&self, r: Result<Event, E>) -> Result<Event, E> {
        if let Ok(e) = &r {
            self.taken(std::slice::from_ref(e));
        }
        r
    }

    /// The next event, waiting for it.
    pub fn recv(&self) -> Result<Event, RecvError> {
        self.one(self.rx.recv())
    }

    /// The next event, waiting `timeout` at most.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<Event, RecvTimeoutError> {
        self.one(self.rx.recv_timeout(timeout))
    }

    /// The next event if one waits.
    pub fn try_recv(&self) -> Result<Event, TryRecvError> {
        self.one(self.rx.try_recv())
    }

    /// All events waiting now.
    pub fn take(&self) -> Vec<Event> {
        let v: Vec<Event> = self.rx.try_iter().collect();
        self.taken(&v);
        v
    }
}

impl CoreHandle {
    /// Starts the core thread; `devices` builds the devices of its ports. `waker` is called
    /// whenever events are waiting. `journals`: where the journals of the consoles are kept
    /// (None: in memory).
    pub fn spawn(
        settings: Settings,
        ext: Arc<dyn Extensions>,
        devices: Arc<dyn DeviceFactory>,
        waker: Option<Waker>,
        journals: Option<JournalFolder>,
    ) -> CoreHandle {
        let (tx, rx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        let mut core =
            Core::new(settings, ext, devices, tx.clone(), Worker::default(), Now::system());
        if let Some(f) = journals {
            core.open_journals(f);
        }
        let events = Events { rx: erx, tx: tx.clone(), backlog: core.backlog() };
        let round = Arc::new(Mutex::new(Instant::now()));
        let rounds = round.clone();
        let thread = std::thread::Builder::new()
            .name("paxcore".into())
            .spawn(move || {
                let out = Outlet { events: etx, waker };
                // A program error outside the guarded hooks (reported by the panic hook) ends
                // the core: the UI still gets the last event instead of waiting for ever.
                if catch_unwind(AssertUnwindSafe(|| run(core, &rx, &out, &rounds))).is_err() {
                    let _ = out.events.send(Event::Stopped { restart: false });
                    if let Some(w) = &out.waker {
                        w();
                    }
                }
            })
            .expect("start the core thread");
        CoreHandle { tx, events, round, thread: Some(thread) }
    }

    /// Queues a command; false if the core has ended.
    pub fn send(&self, c: Command) -> bool {
        self.tx.send(Input::Command(c)).is_ok()
    }

    /// The events, for blocking or polling reads.
    pub fn events(&self) -> &Events {
        &self.events
    }

    /// All events waiting now.
    pub fn take_events(&self) -> Vec<Event> {
        self.events.take()
    }

    /// Ends the core (see [`Command::Shutdown`]) and waits for its thread. Returns the events
    /// not yet taken, the last one is [`Event::Stopped`].
    pub fn shutdown(mut self, keep_links: bool) -> Vec<Event> {
        self.send(Command::Shutdown { keep_links });
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.events.take()
    }
}

/// The program's side of a core: commands in, events out. [`CoreHandle`] is the core in this
/// process; tests put a fake in its place.
pub trait CoreLink {
    /// Queues a command; false if the core has ended.
    fn send(&self, c: Command) -> bool;
    /// The settings of the devices as they have been written, by their ports: the core goes by
    /// them where a change starts no device anew (its name). Only for the core in this process.
    fn devices_written(&self, _devices: Vec<(PortId, config::DeviceKind)>) {}
    /// The servers for other programs as the settings have them, at the start and once they
    /// have been written. Only for the core in this process.
    fn programs_written(&self, _programs: config::Programs) {}
    /// The ports lent to another Paxon ([`config::Device::lent`]) as the settings have them, at
    /// the start and once they have been written. Only for the core in this process.
    fn lent_written(&self, _ports: Vec<PortId>) {}
    /// The devices switched off ([`config::Device::disabled`]), each with its place in the
    /// settings, at the start and once they have been written: no ports, but they keep their
    /// numbers, names and addresses. Only for the core in this process.
    fn disabled_written(&self, _devices: Vec<(u32, config::DeviceKind)>) {}
    /// All events waiting now.
    fn take_events(&self) -> Vec<Event>;
    /// Ends the core (see [`Command::Shutdown`]). Returns the events not yet taken, the last
    /// one is [`Event::Stopped`].
    fn shutdown(self: Box<Self>, keep_links: bool) -> Vec<Event>;
    /// When the core last did anything, if only looking whether there is something to do: one
    /// for which that is minutes ago hangs. None: not known (it is in another process).
    fn last_round(&self) -> Option<Instant> {
        None
    }
    /// Whether the core is a process of its own that starts its devices and keeps its links
    /// in the settings itself (`paxon-core`); false: in this process, started by the window.
    fn separate(&self) -> bool {
        false
    }
    /// Whether the core drives devices of this kind: one of before does not know those added
    /// later ([`crate::knows::DEVICES`]).
    fn drives(&self, _kind: &config::DeviceKind) -> bool {
        true
    }
    /// Whether the core's monitor has a filter: one of before does not
    /// ([`crate::knows::MONITOR_FILTER`]).
    fn filters_monitor(&self) -> bool {
        true
    }
    /// Whether the core has a greeting for the time without a window: one of before does not
    /// ([`crate::knows::AWAY_GREETING`]).
    fn greets_away(&self) -> bool {
        true
    }
    /// Whether a station can have a language of its own: not for a core of before
    /// ([`crate::knows::STATION_LANGUAGE`]).
    fn has_station_languages(&self) -> bool {
        true
    }
    /// Whether the core answers the login of Winlink: one of before does not
    /// ([`crate::knows::WINLINK_PASSWORDS`]).
    fn has_winlink_passwords(&self) -> bool {
        true
    }
    /// Whether the ports of PaxNet have numbers and can be for it alone: not for a core of
    /// before ([`crate::knows::NODE_PORTS`]).
    fn numbers_ports(&self) -> bool {
        true
    }
    /// Whether every device can have a name: before only AXUDP and AXIP devices
    /// ([`crate::knows::DEVICE_NAMES`]).
    fn names_devices(&self) -> bool {
        true
    }
    /// Whether PaxNet has a convers: not for a core of before ([`crate::knows::NODE_CONVERS`]).
    fn has_convers(&self) -> bool {
        true
    }
    /// Whether the prompt of PaxNet has commands of the sysop's own: not for a core of before
    /// ([`crate::knows::NODE_COMMANDS`]).
    fn has_node_commands(&self) -> bool {
        true
    }
    /// Whether PaxNet works on TNCs in host mode and FlexNet too: not for a core of before
    /// ([`crate::knows::NODE_LINK_PORTS`]).
    fn has_node_link_ports(&self) -> bool {
        true
    }
    /// Whether PaxNet can have a mailbox: not for a core of before
    /// ([`crate::knows::NODE_MAILBOX`]).
    fn has_mailbox(&self) -> bool {
        true
    }
    /// Whether the core gives its frames for a recording: one of before does not
    /// ([`Command::Frames`]).
    fn records_frames(&self) -> bool {
        true
    }
    /// Whether the core sends files with YAPP: one of before does not
    /// ([`crate::knows::SEND_YAPP`]).
    fn sends_yapp(&self) -> bool {
        true
    }
    /// Whether the core tells its serial ports alone: one of before does not
    /// ([`Command::SerialPorts`]).
    fn lists_serial_ports(&self) -> bool {
        true
    }
    /// Whether the soundmodem sends test signals: not that of a core of before
    /// ([`Command::TestSignal`]).
    fn sends_test_signals(&self) -> bool {
        true
    }
    /// Whether the core tunes transceivers and keeps radio memories: one of before does not
    /// ([`Command::SetRadio`]).
    fn tunes_radios(&self) -> bool {
        true
    }
    /// Whether a TNC takes another channel access while its port runs: with a core of before the
    /// port starts again ([`Command::SetChannelAccess`]).
    fn sets_channel_access(&self) -> bool {
        true
    }
    /// Whether the core sends TEST frames: one of before does not ([`Command::Ping`]).
    fn pings(&self) -> bool {
        true
    }
    /// Whether the core checks its ports: one of before does not ([`Command::CheckPort`]).
    fn checks_ports(&self) -> bool {
        true
    }
    /// Whether the core tells the spectrum of its soundmodems: one of before does not
    /// ([`Command::Waterfall`]).
    fn tells_waterfall(&self) -> bool {
        true
    }
    /// Whether the core sends a beacon: one of before does not ([`Command::Beacon`]).
    fn sends_beacon(&self) -> bool {
        true
    }
    /// Whether the core has a list of beacons: one of before sends only one, which it does not
    /// keep ([`Command::PutBeacon`]).
    fn keeps_beacons(&self) -> bool {
        true
    }
    /// Whether the core has servers for other programs: one of before does not
    /// ([`Command::ProgramServers`]).
    fn serves_programs(&self) -> bool {
        true
    }
    /// Whether clients on other computers manage the clients' keys: not for a core of before
    /// ([`crate::knows::CLIENT_KEYS`]).
    fn keys_from_afar(&self) -> bool {
        true
    }
    /// Whether the core on another computer is reached through its relay, not at its address
    /// (None: not connected).
    fn through_relay(&self) -> Option<bool> {
        None
    }
    /// Whether the core lends its ports to other Paxons: one of before does not
    /// ([`Command::BorrowPort`]).
    fn lends_ports(&self) -> bool {
        true
    }
    /// The connection to a core in another process; None: the core runs in this process.
    fn link_state(&self) -> Option<LinkState> {
        None
    }
    /// `wait`: the link to the core of this computer starts none of its own while it has
    /// none, it waits for the core of a service being set up (K-8); false again: it starts
    /// one.
    fn wait_for_service(&self, _wait: bool) {}
    /// A link that lost its core tries again now, not after its pause (the window's Try now).
    fn try_now(&self) {}
    /// Whether the core may end with the window: the core of this computer's settings, not
    /// that of the system service (it ends when its last window has gone, unless its settings
    /// or [`Command::KeepRunning`] keep it running).
    fn may_end_with_window(&self) -> bool {
        false
    }
}

/// The connection of a client to a core in another process ([`CoreLink::link_state`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkState {
    /// Where the core listens ("127.0.0.1:9453").
    pub address: String,
    /// The core of this computer's settings, started by the client if it was not running.
    pub local: bool,
    pub connected: bool,
    /// Counts the connections that could not resume where the last one ended: each has lost
    /// what the core sent meanwhile, the client asks for the state again.
    pub generation: u32,
    /// The program version of the core (`4.0.4034`), as its Hello says.
    pub program: String,
    /// The core refused the key (unknown or taken back): the link tries again only after a
    /// while.
    pub refused: bool,
}

impl CoreLink for CoreHandle {
    fn send(&self, c: Command) -> bool {
        CoreHandle::send(self, c)
    }

    fn devices_written(&self, devices: Vec<(PortId, config::DeviceKind)>) {
        let _ = self.tx.send(Input::Devices(devices));
    }

    fn programs_written(&self, programs: config::Programs) {
        let _ = self.tx.send(Input::Programs(programs));
    }

    fn lent_written(&self, ports: Vec<PortId>) {
        let _ = self.tx.send(Input::Lent(ports));
    }

    fn disabled_written(&self, devices: Vec<(u32, config::DeviceKind)>) {
        let _ = self.tx.send(Input::Disabled(devices));
    }

    fn take_events(&self) -> Vec<Event> {
        CoreHandle::take_events(self)
    }

    fn shutdown(self: Box<Self>, keep_links: bool) -> Vec<Event> {
        CoreHandle::shutdown(*self, keep_links)
    }

    fn last_round(&self) -> Option<Instant> {
        Some(*self.round.lock().unwrap_or_else(|e| e.into_inner()))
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

/// Where the events of the core go.
struct Outlet {
    events: Sender<Event>,
    waker: Option<Waker>,
}

impl Outlet {
    /// Passes the events of the core on and wakes the UI if there were any.
    fn flush(&self, core: &mut Core) {
        let mut any = false;
        for e in core.drain_events() {
            let _ = self.events.send(e);
            any = true;
        }
        if any && let Some(w) = &self.waker {
            w();
        }
    }
}

/// The loop of the core thread, until the end of the program has been asked for.
fn run(mut core: Core, rx: &Receiver<Input>, out: &Outlet, round: &Mutex<Instant>) {
    out.flush(&mut core);
    let mut next = core.poll(Now::system());
    while !core.quit() {
        let begun = Instant::now();
        *round.lock().unwrap_or_else(|e| e.into_inner()) = begun;
        let first = match rx.recv_timeout(next.saturating_duration_since(begun).min(ROUND)) {
            Ok(i) => Some(i),
            Err(RecvTimeoutError::Timeout) => None,
            // cannot happen: the core holds a sender itself
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let now = Now::system();
        if first.is_some() {
            core.handle_waiting(first, rx, now);
        }
        if !core.quit() {
            next = core.poll(now);
        }
        out.flush(&mut core);
    }
    core.finish(rx, Now::system());
    out.flush(&mut core);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::INPUT_BATCH;
    use crate::ext::NoExtensions;

    /// The core tells when it last went round: again with every input.
    #[test]
    fn the_core_tells_its_rounds() {
        let core = CoreHandle::spawn(
            Settings::default(),
            Arc::new(NoExtensions),
            Arc::new(crate::device::NoDevices),
            None,
            None,
        );
        let before = Instant::now();
        assert!(core.send(Command::SetChannels { channels: 4 }));
        let until = before + Duration::from_secs(10);
        while core.last_round().is_none_or(|t| t < before) {
            assert!(Instant::now() < until, "no round");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn inputs_are_taken_in_bounded_batches() {
        let (tx, rx) = mpsc::channel();
        let now = Now::system();
        let mut core = Core::new(
            Settings::default(),
            Arc::new(NoExtensions),
            Arc::new(crate::device::NoDevices),
            tx.clone(),
            Worker::manual(),
            now,
        );
        assert_eq!(core.drain_events().count(), 1, "the channels");
        // each of these commands leaves one event
        for _ in 0..3 * INPUT_BATCH {
            tx.send(Input::Command(Command::SetChannels { channels: 4 })).unwrap();
        }
        let first = rx.try_recv().ok();
        assert_eq!(core.handle_waiting(first, &rx, now), INPUT_BATCH);
        assert_eq!(core.drain_events().count(), INPUT_BATCH, "the rest waits for the next round");
        assert_eq!(rx.try_iter().count(), 2 * INPUT_BATCH);

        // the end of the program ends the batch
        tx.send(Input::Command(Command::Shutdown { keep_links: false })).unwrap();
        tx.send(Input::Command(Command::SetChannels { channels: 4 })).unwrap();
        assert_eq!(core.handle_waiting(None, &rx, now), 1);
        assert!(core.quit() && core.drain_events().count() == 0);
    }
}
