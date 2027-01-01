//! A core for the tests of the program: it keeps the commands sent to it and hands out the
//! events a test has put into it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use paxcore::{Command, CoreLink, Event, LinkState};
use services::sounds::{NullBackend, Sounds};

use super::Deps;

/// The commands sent and the events waiting, shared by the fake core and the test.
#[derive(Clone, Default)]
pub(super) struct FakeCore {
    pub(super) sent: Arc<Mutex<Vec<Command>>>,
    pub(super) events: Arc<Mutex<VecDeque<Event>>>,
    /// Set: a core in a process of its own, connected like this.
    pub(super) link: Arc<Mutex<Option<LinkState>>>,
    /// Set: what is sent does not go (a broken connection).
    pub(super) refuse: Arc<std::sync::atomic::AtomicBool>,
    /// Set: a core of before, without the frames for a recording, a filter of the monitor
    /// and the kinds of device added later.
    pub(super) old: Arc<std::sync::atomic::AtomicBool>,
    /// Set: a core that knows only one beacon.
    pub(super) one_beacon: Arc<std::sync::atomic::AtomicBool>,
    /// What the link says of the way to the core ([`CoreLink::through_relay`]).
    pub(super) by_relay: Arc<Mutex<Option<bool>>>,
    /// How often the window asked the link to try again now.
    pub(super) tried: Arc<std::sync::atomic::AtomicUsize>,
}

impl FakeCore {
    /// Puts an event into the queue; the program takes it at the next `Wake`.
    pub(super) fn push(&self, e: Event) {
        self.events.lock().unwrap().push_back(e);
    }

    /// The commands sent since the last call.
    pub(super) fn take_sent(&self) -> Vec<Command> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

impl CoreLink for FakeCore {
    fn send(&self, c: Command) -> bool {
        if self.refuse.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        self.sent.lock().unwrap().push(c);
        true
    }

    fn take_events(&self) -> Vec<Event> {
        self.events.lock().unwrap().drain(..).collect()
    }

    fn shutdown(self: Box<Self>, keep_links: bool) -> Vec<Event> {
        self.send(Command::Shutdown { keep_links });
        let mut v = self.take_events();
        v.push(Event::Stopped { restart: false });
        v
    }

    fn drives(&self, kind: &config::DeviceKind) -> bool {
        paxcore::knows::device(kind).is_none()
            || !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn filters_monitor(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn greets_away(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_station_languages(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_winlink_passwords(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn numbers_ports(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn names_devices(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn lends_ports(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_node_link_ports(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_mailbox(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_node_commands(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn has_convers(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn sends_yapp(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn records_frames(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn lists_serial_ports(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn sends_test_signals(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn pings(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn checks_ports(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn tells_waterfall(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn sets_channel_access(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn tunes_radios(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn keys_from_afar(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn through_relay(&self) -> Option<bool> {
        *self.by_relay.lock().unwrap()
    }

    fn serves_programs(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn sends_beacon(&self) -> bool {
        !self.old.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn keeps_beacons(&self) -> bool {
        self.sends_beacon() && !self.one_beacon.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn separate(&self) -> bool {
        self.link.lock().unwrap().is_some()
    }

    fn try_now(&self) {
        self.tried.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    fn link_state(&self) -> Option<LinkState> {
        self.link.lock().unwrap().clone()
    }

    fn may_end_with_window(&self) -> bool {
        self.link.lock().unwrap().as_ref().is_some_and(|l| l.local)
    }
}

thread_local! {
    /// The fake core of the program the test of this thread started last.
    static LAST: std::cell::RefCell<Option<FakeCore>> = const { std::cell::RefCell::new(None) };
}

/// A fake core, no sound, no questions; [`last`] gives the test the core.
pub(super) fn deps() -> Deps {
    // the core of this computer's settings, as the window always has one in a process of its
    // own (a test makes it one on another computer)
    let core = FakeCore::default();
    *core.link.lock().unwrap() = Some(LinkState {
        address: "127.0.0.1:7040".into(),
        local: true,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    LAST.with(|l| *l.borrow_mut() = Some(core.clone()));
    Deps {
        core: Box::new(core),
        sounds: Sounds::with_backend(Box::new(NullBackend)),
        questions: false,
        outside: false,
    }
}

/// The fake core of the program this thread started last.
pub(super) fn last() -> FakeCore {
    LAST.with(|l| l.borrow().clone()).expect("a program started with the fake core")
}
