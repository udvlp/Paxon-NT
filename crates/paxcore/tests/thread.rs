//! The core in its thread ([`CoreHandle`]) with the real clock: what the thread and the worker
//! that opens and closes the ports add to the core. Everything else is tested without threads
//! on a virtual clock (`core.rs`, `link.rs`).
//!
//! Nothing here sleeps to let something happen: the tests wait for an event, a message of
//! the port or the end of a thread; [`TIMEOUT`] only bounds a test that fails.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ax25::Params;
use paxcore::PortId;
use paxcore::testing::ch;
use paxcore::{
    Command, ConnStatus, ConnectError, CoreHandle, DeviceStatus, DisconnectReason, Event,
    IncomingConnect, LinkCommand, LinkDevice, LinkParams, LoopbackPort, MyCall, NoDevices,
    NoExtensions, OutputKind, Port, PortError, PortInfo, PortSink, Settings, TestDevices,
};

const TIMEOUT: Duration = Duration::from_secs(10);

fn params() -> Params {
    Params { irtt: 100, t2: 10, t3: 0, n2: 3, max_frame: 7, ..Params::default() }
}

fn settings(call: &str, ssids: &[u8]) -> Settings {
    Settings {
        my_calls: vec![MyCall::new(call, ssids)],
        version: "3.7".into(),
        ..Settings::default()
    }
}

struct Station {
    core: CoreHandle,
    devices: Arc<TestDevices>,
    log: Vec<Event>,
    pending: Vec<Event>,
    wakes: Arc<AtomicUsize>,
}

impl Station {
    fn new(s: Settings, port: LoopbackPort) -> Station {
        Station::with_ext(s, port, Arc::new(NoExtensions))
    }

    fn with_ext(s: Settings, port: LoopbackPort, ext: Arc<dyn paxcore::Extensions>) -> Station {
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        let devices = Arc::new(TestDevices::new());
        let core = CoreHandle::spawn(
            s,
            ext,
            devices.clone(),
            Some(Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            })),
            None,
        );
        let st = Station { core, devices, log: Vec::new(), pending: Vec::new(), wakes };
        st.cmd(st.devices.add_port(PortId(0), Box::new(port), params(), Vec::new()));
        st
    }

    fn cmd(&self, c: Command) {
        assert!(self.core.send(c));
    }

    /// Waits until an event not yet waited for matches; all events go into the log.
    fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Event {
        if let Some(i) = self.pending.iter().position(&f) {
            return self.pending.remove(i);
        }
        let end = Instant::now() + TIMEOUT;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.core.events().recv_timeout(left) {
                Ok(e) => {
                    self.log.push(e.clone());
                    if f(&e) {
                        return e;
                    }
                    self.pending.push(e);
                }
                Err(_) => panic!("timeout waiting for {what}; events: {:#?}", self.log),
            }
        }
    }

    /// Waits until the received text of a channel contains `s`.
    fn wait_text(&mut self, channel: usize, kind: OutputKind, s: &str) {
        if self.text(channel, kind).contains(s) {
            return;
        }
        let end = Instant::now() + TIMEOUT;
        while !self.text(channel, kind).contains(s) {
            let left = end.saturating_duration_since(Instant::now());
            match self.core.events().recv_timeout(left) {
                Ok(e) => {
                    self.log.push(e.clone());
                    self.pending.push(e);
                }
                Err(_) => panic!(
                    "timeout waiting for {s:?} in channel {channel}: {:?}",
                    self.text(channel, kind)
                ),
            }
        }
    }

    fn text(&self, channel: usize, kind: OutputKind) -> String {
        self.log
            .iter()
            .filter_map(|e| match e {
                Event::Output { channel: c, kind: k, text }
                    if c.index() == channel && *k == kind =>
                {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn connected(&mut self, channel: usize) {
        self.wait(
            "connected",
            |e| matches!(e, Event::Connected { channel: c, .. } if c.get() == channel),
        );
    }

    fn disconnected(&mut self, channel: usize) -> DisconnectReason {
        match self.wait(
            "disconnected",
            |e| matches!(e, Event::Disconnected { channel: c, .. } if c.get() == channel),
        ) {
            Event::Disconnected { reason, .. } => reason,
            _ => unreachable!(),
        }
    }

    fn connect(&mut self, my_call: &str, path: &str) -> Result<usize, ConnectError> {
        self.cmd(Command::Connect {
            request: paxcore::RequestId::default(),
            channel: None,
            port: PortId(0),
            radio: None,
            my_call: my_call.into(),
            path: path.into(),
        });
        match self.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
            Event::ConnectResult { channel, result, .. } => {
                result.map(|_| channel.map_or(0, paxcore::ChannelNo::get))
            }
            _ => unreachable!(),
        }
    }
}

fn pair(sa: Settings, sb: Settings) -> (Station, Station) {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    (Station::new(sa, pa), Station::new(sb, pb))
}

#[test]
fn connect_text_disconnect() {
    let mut sb = settings("DB0TST", &[0]);
    sb.greeting = "Willkommen bei DB0TST\n".into();
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), sb);

    let no = a.connect("DG1FAZ", "db0tst").unwrap();
    assert_eq!(no, 1);
    a.connected(1);
    b.connected(1);
    a.wait("channel info", |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected && i.call == "DB0TST"));
    b.wait(
        "channel info",
        |e| matches!(e, Event::Channel { info: i } if i.call == "DG1FAZ-1" && !i.outgoing),
    );
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-1: Verbunden mit DB0TST\n"));

    // greeting; the SID of B is hidden
    a.wait_text(1, OutputKind::Received, "Willkommen bei DB0TST\n");
    assert!(!a.text(1, OutputKind::Received).contains("{Paxon"));

    // A -> B: line ends and umlauts in code page 1252, echo in A
    a.cmd(Command::SendText { channel: ch(1), text: "Hallo Grüße\r\nzweite Zeile\n".into() });
    b.wait_text(1, OutputKind::Received, "Hallo Grüße\nzweite Zeile\n");
    a.wait_text(1, OutputKind::Sent, "Hallo Grüße\nzweite Zeile\n");
    // the SID of A (answer to B's) is hidden in B
    assert!(
        !b.text(1, OutputKind::Received).contains("{Paxon"),
        "{}",
        b.text(1, OutputKind::Received)
    );

    // B -> A
    b.cmd(Command::SendText { channel: ch(1), text: "Antwort ÄÖÜäöüß\n".into() });
    a.wait_text(1, OutputKind::Received, "Antwort ÄÖÜäöüß\n");

    // a long text in several frames
    let long: String =
        (0..40).map(|i| format!("Zeile {i:02} 0123456789abcdefghijklmnopqrstuvwxyz\n")).collect();
    a.cmd(Command::SendText { channel: ch(1), text: long.clone() });
    b.wait_text(1, OutputKind::Received, &long);

    a.cmd(Command::Disconnect { channel: ch(1) });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-1: Getrennt von DB0TST\n\n"));
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Getrennt von DG1FAZ-1\n\n"));
    assert!(a.wakes.load(Ordering::SeqCst) > 0);
}

/// A station database with a program error.
struct CrashExt;

impl paxcore::Extensions for CrashExt {
    fn incoming(&self, _call: &str) -> Option<IncomingConnect> {
        panic!("test: extension fails");
    }
}

#[test]
fn program_error_in_the_core_thread_reports_the_end() {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::with_ext(settings("DB0TST", &[0]), pb, Arc::new(CrashExt));
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0TST".into(),
    });
    b.wait("the end of the core", |e| matches!(e, Event::Stopped { .. }));
    assert!(b.wakes.load(Ordering::SeqCst) > 0);
}

/// A loopback end whose open and close wait until the test lets them go (a serial port that
/// hangs, a TNC that is deinitialised).
struct SlowPort {
    inner: LoopbackPort,
    /// Tells the test where the port is: "open", "close", "closed".
    at: mpsc::Sender<&'static str>,
    open_gate: mpsc::Receiver<()>,
    close_gate: mpsc::Receiver<()>,
}

/// The test's end of a [`SlowPort`]: a message lets one open or close go on, dropping the
/// sender all of them.
struct SlowGates {
    at: mpsc::Receiver<&'static str>,
    open: mpsc::Sender<()>,
    close: mpsc::Sender<()>,
}

impl SlowGates {
    fn at(&self) -> &'static str {
        self.at.recv_timeout(TIMEOUT).expect("the port is opened or closed")
    }
}

impl SlowPort {
    fn new(inner: LoopbackPort) -> (SlowPort, SlowGates) {
        let (at_tx, at) = mpsc::channel();
        let (open, open_gate) = mpsc::channel();
        let (close, close_gate) = mpsc::channel();
        (SlowPort { inner, at: at_tx, open_gate, close_gate }, SlowGates { at, open, close })
    }
}

impl Port for SlowPort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        let _ = self.at.send("open");
        let _ = self.open_gate.recv();
        self.inner.open(sink)
    }

    fn send(&mut self, frame: &[u8]) {
        self.inner.send(frame);
    }

    fn close(&mut self) {
        let _ = self.at.send("close");
        let _ = self.close_gate.recv();
        self.inner.close();
        let _ = self.at.send("closed");
    }
}

fn bare_station(s: Settings) -> Station {
    let devices = Arc::new(TestDevices::new());
    Station {
        core: CoreHandle::spawn(s, Arc::new(NoExtensions), devices.clone(), None, None),
        devices,
        log: Vec::new(),
        pending: Vec::new(),
        wakes: Arc::new(AtomicUsize::new(0)),
    }
}

fn channels(st: &mut Station, n: usize) {
    st.cmd(Command::SetChannels { channels: n });
    st.wait("channels", |e| matches!(e, Event::Channels { count: c } if *c == n));
}

/// While a port is opened or closed, the core goes on with everything else; what was asked of
/// the port in the meantime happens once it is open.
#[test]
fn opening_and_closing_a_port_does_not_hold_up_the_core() {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = bare_station(settings("DG1FAZ", &[0]));
    let mut b = Station::new(settings("DB0TST", &[0]), pb);
    // after the stations: a failing test lets the port go before the cores end
    let (slow, gates) = SlowPort::new(pa);

    a.cmd(a.devices.add_port(PortId(0), Box::new(slow), params(), Vec::new()));
    assert_eq!(gates.at(), "open");
    a.wait("init", |e| matches!(e, Event::PortStatus { status: paxcore::DeviceStatus::Init, .. }));
    // the open hangs; the core still answers
    channels(&mut a, 5);
    // a connect on the port waits for it instead of failing
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0TST".into(),
    });
    gates.open.send(()).unwrap();
    a.wait("ready", |e| {
        matches!(e, Event::PortStatus { status: paxcore::DeviceStatus::Ready, .. })
    });
    match a.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
        Event::ConnectResult { channel, result, .. } => {
            assert_eq!((channel, result), (Some(ch(1)), Ok(())))
        }
        _ => unreachable!(),
    }
    a.connected(1);
    b.connected(1);

    // the close hangs; the port is gone for the core at once, the other side got the DISC
    a.cmd(Command::RemovePort { port: PortId(0) });
    assert_eq!(gates.at(), "close");
    a.wait("inactive", |e| {
        matches!(e, Event::PortStatus { status: paxcore::DeviceStatus::Inactive, .. })
    });
    channels(&mut a, 6);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);

    // the end of the program waits for the close
    let core = std::mem::replace(
        &mut a.core,
        CoreHandle::spawn(
            settings("X", &[0]),
            Arc::new(NoExtensions),
            Arc::new(NoDevices),
            None,
            None,
        ),
    );
    let (done_tx, done) = mpsc::channel();
    let end = std::thread::spawn(move || {
        core.shutdown(false);
        done_tx.send(()).unwrap();
    });
    assert!(done.recv_timeout(Duration::from_millis(50)).is_err(), "the close still hangs");
    gates.close.send(()).unwrap();
    done.recv_timeout(TIMEOUT).expect("the core ends");
    end.join().unwrap();
    assert_eq!(gates.at.try_iter().collect::<Vec<_>>(), ["closed"]);
}

/// A port removed while it is opened is closed as soon as the open is through.
#[test]
fn port_removed_while_it_opens() {
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let mut a = bare_station(settings("DG1FAZ", &[0]));
    let (slow, gates) = SlowPort::new(pa);
    a.cmd(a.devices.add_port(PortId(0), Box::new(slow), params(), Vec::new()));
    assert_eq!(gates.at(), "open");
    a.cmd(Command::RemovePort { port: PortId(0) });
    a.wait("inactive", |e| {
        matches!(e, Event::PortStatus { status: paxcore::DeviceStatus::Inactive, .. })
    });
    // nothing is there to connect on
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::NoDevice));
    gates.open.send(()).unwrap();
    gates.close.send(()).unwrap();
    assert_eq!(gates.at(), "close");
    assert_eq!(gates.at(), "closed");
    assert!(
        a.log
            .iter()
            .all(|e| !matches!(e, Event::PortStatus { status: paxcore::DeviceStatus::Ready, .. })),
        "{:#?}",
        a.log
    );
}

/// A device whose close waits until the test lets it go (a TNC that is deinitialised).
struct SlowDevice {
    at: Sender<&'static str>,
    gate: Receiver<()>,
}

impl LinkDevice for SlowDevice {
    fn command(&self, _: LinkCommand) -> bool {
        true
    }

    fn close(&mut self, _keep_links: bool) {
        let _ = self.at.send("close");
        let _ = self.gate.recv();
        let _ = self.at.send("closed");
    }
}

/// While a link device is closed, the core goes on; the end of the program waits for it.
#[test]
fn closing_a_link_device_does_not_hold_up_the_core() {
    let mut a = bare_station(settings("DG1FAZ", &[1]));
    let (at_tx, at) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let open: paxcore::LinkOpener =
        Box::new(move |_, _| Box::new(SlowDevice { at: at_tx, gate }) as Box<dyn LinkDevice>);
    a.cmd(a.devices.add_link_port(PortId(0), open, LinkParams::default(), Vec::new()));
    a.cmd(Command::RemovePort { port: PortId(0) });
    assert_eq!(at.recv_timeout(TIMEOUT), Ok("close"));
    a.wait("inactive", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Inactive, .. }));
    channels(&mut a, 5);

    let core = std::mem::replace(
        &mut a.core,
        CoreHandle::spawn(
            Settings::default(),
            Arc::new(NoExtensions),
            Arc::new(NoDevices),
            None,
            None,
        ),
    );
    let (done_tx, done) = mpsc::channel();
    let end = std::thread::spawn(move || {
        core.shutdown(false);
        done_tx.send(()).unwrap();
    });
    assert!(done.recv_timeout(Duration::from_millis(50)).is_err(), "the close still hangs");
    release.send(()).unwrap();
    done.recv_timeout(TIMEOUT).expect("the core ends");
    end.join().unwrap();
    assert_eq!(at.try_iter().collect::<Vec<_>>(), ["closed"]);
}
