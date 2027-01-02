//! Cores without threads on one virtual clock, for tests: nothing sleeps and nothing waits for
//! wall-clock time, so a test runs the same way every time.
//!
//! A [`TestNet`] holds the clock and the cores made with [`TestNet::core`]. A [`TestCore`] is
//! used like a [`CoreHandle`](crate::CoreHandle): commands in, events out. Nothing happens by
//! itself: [`TestNet::settle`] lets every core take what waits for it (commands, the frames a
//! [`LoopbackPort`](crate::LoopbackPort) of another core sent, the events of a link device)
//! until all are quiet, [`TestNet::step`] moves the clock to the next timer of a core, and
//! [`TestNet::run_until`] does both until the test has seen what it waits for.
//!
//! Ports are opened and closed as soon as the core asks for it, unless the test holds that
//! back ([`TestCore::hold_jobs`]) to play a device that takes its time.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use jiff::civil::{DateTime, date};

use crate::api::{ChannelNo, Command, Console, Event, Settings};
use crate::clock::Now;
use crate::core::{Backlog, Core, Input};
use crate::device::TestDevices;
use crate::ext::Extensions;
use crate::ids::PortId;
use crate::journal::JournalFolder;
use crate::worker::Worker;

/// The clock never stands still between two steps: a timer that stays due cannot hold a test
/// in an endless loop.
const MIN_STEP: Duration = Duration::from_millis(1);

struct Slot {
    core: Core,
    devices: Arc<TestDevices>,
    tx: Sender<Input>,
    rx: Receiver<Input>,
    events: Vec<Event>,
    backlog: Arc<Backlog>,
    /// When the core wants to be polled again at the latest.
    next: Instant,
    hold_jobs: bool,
    stopped: bool,
}

impl Slot {
    /// Lets the core take what waits for it at the time `now`; `due`: also when nothing
    /// waits (a timer has expired). Returns whether there was anything.
    fn turn(&mut self, now: Now, due: bool) -> bool {
        if self.stopped {
            return false;
        }
        let taken = self.core.handle_waiting(None, &self.rx, now);
        let jobs = if self.hold_jobs { 0 } else { self.core.worker().waiting() };
        if taken == 0 && jobs == 0 && !due {
            return false;
        }
        if !self.core.quit() {
            self.next = self.core.poll(now);
            for _ in 0..jobs {
                self.core.worker().run_next();
            }
        }
        if self.core.quit() {
            self.core.finish(&self.rx, now);
            self.stopped = true;
        }
        self.events.extend(self.core.drain_events());
        true
    }
}

struct Net {
    start: Now,
    now: Now,
    cores: Vec<Slot>,
}

impl Net {
    fn settle(&mut self) {
        let now = self.now;
        let mut first = true;
        loop {
            let mut any = false;
            for s in &mut self.cores {
                // expired timers count in the first round only: one that stays due must not
                // keep the net from getting quiet
                any |= s.turn(now, first && s.next <= now.at);
            }
            if !any {
                break;
            }
            first = false;
        }
    }

    /// The next time a core wants to be polled.
    fn next_timer(&self) -> Option<Instant> {
        self.cores.iter().filter(|s| !s.stopped).map(|s| s.next).min()
    }

    fn set_time(&mut self, at: Instant) {
        self.now = self.start.after(at.saturating_duration_since(self.start.at));
    }

    /// Moves the clock to the next timer, `limit` at the latest, and settles.
    fn step(&mut self, limit: Instant) {
        self.settle();
        let floor = self.now.at + MIN_STEP;
        let at = self.next_timer().map_or(limit, |t| t.max(floor)).min(limit.max(floor));
        self.set_time(at);
        self.settle();
    }
}

/// The virtual clock and the cores that run on it. A clone is the same net.
#[derive(Clone)]
pub struct TestNet {
    net: Rc<RefCell<Net>>,
}

impl Default for TestNet {
    fn default() -> TestNet {
        TestNet::new()
    }
}

impl TestNet {
    /// A net without cores. Its clock shows [`TestNet::START`].
    pub fn new() -> TestNet {
        let utc = TestNet::START
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .map_or(jiff::Timestamp::UNIX_EPOCH, |z| z.timestamp());
        let start = Now { at: Instant::now(), wall: TestNet::START, utc };
        TestNet { net: Rc::new(RefCell::new(Net { start, now: start, cores: Vec::new() })) }
    }

    /// Date and time of day of the virtual clock when the net is made (the timestamp lines).
    pub const START: DateTime = date(2026, 12, 8).at(14, 5, 33, 0);

    /// A new core on this net. Its devices are those handed to [`TestCore::devices`].
    pub fn core(&self, settings: Settings, ext: Arc<dyn Extensions>) -> TestCore {
        let mut net = self.net.borrow_mut();
        let (tx, rx) = mpsc::channel();
        let now = net.now;
        let devices = Arc::new(TestDevices::new());
        let core = Core::new(settings, ext, devices.clone(), tx.clone(), Worker::manual(), now);
        net.cores.push(Slot {
            backlog: core.backlog(),
            core,
            devices,
            tx,
            rx,
            events: Vec::new(),
            next: now.at,
            hold_jobs: false,
            stopped: false,
        });
        TestCore { net: self.clone(), id: net.cores.len() - 1 }
    }

    /// The virtual time that has passed since the net was made.
    pub fn elapsed(&self) -> Duration {
        let net = self.net.borrow();
        net.now.at.saturating_duration_since(net.start.at)
    }

    /// Every core takes what waits for it, again and again until none has anything left. The
    /// clock stands still meanwhile.
    pub fn settle(&self) {
        self.net.borrow_mut().settle();
    }

    /// Settles, moves the clock to the next timer of a core (one second at most) and settles
    /// again.
    pub fn step(&self) {
        let mut net = self.net.borrow_mut();
        let limit = net.now.at + Duration::from_secs(1);
        net.step(limit);
    }

    /// Lets the time `d` pass, with every timer that expires in it.
    pub fn advance(&self, d: Duration) {
        let mut net = self.net.borrow_mut();
        let end = net.now.at + d;
        while net.now.at < end {
            net.step(end);
        }
    }

    /// Steps until `done` says so; false if the virtual time `limit` passes first. `done` is
    /// asked after every step and may use the cores.
    pub fn run_until(&self, limit: Duration, mut done: impl FnMut() -> bool) -> bool {
        let end = self.elapsed() + limit;
        self.settle();
        loop {
            if done() {
                return true;
            }
            if self.elapsed() >= end {
                return false;
            }
            self.step();
        }
    }
}

/// One core of a [`TestNet`].
pub struct TestCore {
    net: TestNet,
    id: usize,
}

impl TestCore {
    fn slot<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> R {
        f(&mut self.net.net.borrow_mut().cores[self.id])
    }

    /// The net of this core.
    pub fn net(&self) -> &TestNet {
        &self.net
    }

    /// The devices of this core's ports: what a test hands in here is what the core builds.
    pub fn devices(&self) -> Arc<TestDevices> {
        self.slot(|s| s.devices.clone())
    }

    /// Works on the core itself; it runs when the net settles next.
    #[cfg(test)]
    pub(crate) fn with_core<R>(&self, f: impl FnOnce(&mut Core) -> R) -> R {
        self.slot(|s| {
            let r = f(&mut s.core);
            let _ = s.tx.send(Input::Wake);
            r
        })
    }

    /// The journals kept in files in `folder`, as [`CoreHandle::spawn`](crate::CoreHandle::spawn)
    /// does at the start.
    pub fn open_journals(&self, folder: JournalFolder) {
        self.slot(|s| s.core.open_journals(folder));
    }

    /// Queues a command: the core takes it when the net settles next. False if the core has
    /// ended.
    pub fn send(&self, c: Command) -> bool {
        self.slot(|s| !s.stopped && s.tx.send(Input::Command(c)).is_ok())
    }

    /// The ports lent ([`CoreLink::lent_written`](crate::CoreLink::lent_written)).
    pub fn lent(&self, ports: Vec<PortId>) {
        self.slot(|s| s.tx.send(Input::Lent(ports)).is_ok());
    }

    /// The devices switched off
    /// ([`CoreLink::disabled_written`](crate::CoreLink::disabled_written)).
    pub fn disabled(&self, devices: Vec<(u32, config::DeviceKind)>) {
        self.slot(|s| s.tx.send(Input::Disabled(devices)).is_ok());
    }

    /// Settles the net and returns the events of this core not yet taken. Received data counts
    /// as waiting for the UI until taken here (see [`CoreHandle`](crate::CoreHandle)).
    pub fn take_events(&self) -> Vec<Event> {
        self.net.settle();
        self.slot(|s| {
            let events = std::mem::take(&mut s.events);
            if s.backlog.taken(&events) {
                let _ = s.tx.send(Input::Wake);
            }
            events
        })
    }

    /// Ends the core (see [`Command::Shutdown`]). Returns the events not yet taken, the last
    /// one is [`Event::Stopped`].
    pub fn shutdown(&self, keep_links: bool) -> Vec<Event> {
        self.send(Command::Shutdown { keep_links });
        self.take_events()
    }

    /// While held, the ports this core wants opened or closed wait for [`TestCore::run_job`].
    pub fn hold_jobs(&self, hold: bool) {
        self.slot(|s| s.hold_jobs = hold);
    }

    /// The ports waiting to be opened or closed.
    pub fn jobs(&self) -> usize {
        self.slot(|s| s.core.worker().waiting())
    }

    /// Opens or closes the port that waits longest; false if none waits. The core learns of
    /// it when the net settles next.
    pub fn run_job(&self) -> bool {
        self.slot(|s| s.core.worker().run_next())
    }
}

impl Drop for TestCore {
    /// Like a dropped [`CoreHandle`](crate::CoreHandle): the core ends without keeping its
    /// links.
    fn drop(&mut self) {
        // not while the net is at work (a test that fails in the middle of a step)
        let Ok(mut net) = self.net.net.try_borrow_mut() else {
            return;
        };
        let now = net.now;
        let s = &mut net.cores[self.id];
        if !s.stopped {
            let _ = s.tx.send(Input::Command(Command::Shutdown { keep_links: false }));
            s.hold_jobs = false;
            while !s.stopped && s.turn(now, false) {}
        }
    }
}

/// A channel or a console by its number (0: the monitor), for tests: `ch(1)`. Panics for a
/// number that is none.
#[track_caller]
pub fn ch<T: TryFrom<u8>>(n: u8) -> T {
    T::try_from(n).unwrap_or_else(|_| panic!("no channel {n}"))
}

/// Channels 1 and 2 for patterns, which take no function.
pub const CH1: ChannelNo = ChannelNo::FIRST;
pub const CH2: ChannelNo = ChannelNo::new(2).unwrap();
/// The console of channel 1.
pub const CON1: Console = Console::Channel(CH1);
