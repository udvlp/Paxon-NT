//! A core with a link port (hostmode TNC, FlexNet) driven by a fake device: the test plays
//! the device, sends its events and checks the commands the core gives it.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use devices::hostmode::{DiscLevel, LinkStatus as DevLinkStatus, MonitorFrame, Reason, Refusal};
use devices::{DeviceEvent, DeviceStatus as DevStatus};
use paxcore::{
    Command, ConnStatus, ConnectError, CoreHandle, DeviceStatus, DisconnectReason, Event,
    HostmodeCommand, HostmodeEvent, HostmodeSink, IncomingConnect, LinkDevice, LinkParams, MyCall,
    NoExtensions, OutputKind, RadioPort, RestoredLink, SavedLink, Settings, Startup,
};

const TIMEOUT: Duration = Duration::from_secs(10);

fn settings(call: &str, ssids: &[u8]) -> Settings {
    Settings {
        my_calls: vec![MyCall::new(call, ssids)],
        version: "3.7".into(),
        ..Settings::default()
    }
}

/// The device side shared between the fake device and the test.
#[derive(Default)]
struct Shared {
    sink: Option<HostmodeSink>,
    startup: Option<Startup>,
    closed: Option<bool>,
}

struct FakeDevice {
    commands: Sender<HostmodeCommand>,
    shared: Arc<Mutex<Shared>>,
}

impl LinkDevice for FakeDevice {
    fn command(&self, command: HostmodeCommand) -> bool {
        self.shared.lock().unwrap().closed.is_none() && self.commands.send(command).is_ok()
    }

    fn close(&mut self, keep_links: bool) {
        let mut s = self.shared.lock().unwrap();
        if s.closed.is_none() {
            s.closed = Some(keep_links);
            if let Some(sink) = s.sink.take() {
                sink.device(DeviceEvent::Closed);
            }
        }
    }
}

/// The test's end of the fake device.
struct Tnc {
    commands: Receiver<HostmodeCommand>,
    shared: Arc<Mutex<Shared>>,
}

impl Tnc {
    /// The opener for Command::AddLinkPort and the test's end.
    fn new() -> (paxcore::LinkOpener, Tnc) {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        let open: paxcore::LinkOpener = Box::new(move |sink, startup| {
            {
                let mut g = s.lock().unwrap();
                g.sink = Some(sink);
                g.startup = Some(startup);
            }
            Box::new(FakeDevice { commands: tx, shared: s }) as Box<dyn LinkDevice>
        });
        (open, Tnc { commands: rx, shared })
    }

    fn event(&self, e: HostmodeEvent) {
        let g = self.shared.lock().unwrap();
        assert!(g.sink.as_ref().expect("device open").send(e));
    }

    /// The start of a device: Init, Opened, its radio ports, Ready.
    fn start(&self) {
        self.event(HostmodeEvent::Device(DeviceEvent::Status {
            status: DevStatus::Init,
            text: "Öffnen der Schnittstelle".into(),
        }));
        self.event(HostmodeEvent::Device(DeviceEvent::Opened {
            radio_name: "TNC3".into(),
            radio_id: "HM3".into(),
        }));
        self.event(HostmodeEvent::Info {
            device_name: "TNC3".into(),
            version: "TheFirmware 2.7".into(),
            ports: vec![
                RadioPort { name: "TNC3 Port 1".into(), handle: 1, id: "HM31".into() },
                RadioPort { name: "TNC3 Port 2".into(), handle: 2, id: "HM32".into() },
            ],
            pactor_channel: None,
        });
        self.event(HostmodeEvent::Device(DeviceEvent::Status {
            status: DevStatus::Ready,
            text: String::new(),
        }));
    }

    /// The next command the core gives the device that `f` accepts; others are skipped.
    fn expect(&self, what: &str, f: impl Fn(&HostmodeCommand) -> bool) -> HostmodeCommand {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Vec::new();
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.commands.recv_timeout(left) {
                Ok(c) if f(&c) => return c,
                Ok(c) => seen.push(c),
                Err(_) => panic!("timeout waiting for {what}; commands: {seen:#?}"),
            }
        }
    }

    /// The data sent on a link until it contains `s`.
    fn expect_data(&self, handle: u16, s: &[u8]) -> Vec<u8> {
        let mut all = Vec::new();
        while !all.windows(s.len()).any(|w| w == s) {
            match self.expect("data", |c| matches!(c, HostmodeCommand::Send { .. })) {
                HostmodeCommand::Send { handle: h, data } if h == handle => {
                    all.extend_from_slice(&data)
                }
                c => panic!("data for another link: {c:?}"),
            }
        }
        all
    }

    /// No command arrives for a while.
    fn quiet(&self, d: Duration) -> Vec<HostmodeCommand> {
        let end = Instant::now() + d;
        let mut v = Vec::new();
        while let Ok(c) = self.commands.recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            v.push(c);
        }
        v
    }

    fn link_status(&self, handle: u16, state: u8, unack: usize) {
        self.link_status_disc(handle, state, unack, false);
    }

    fn link_status_disc(&self, handle: u16, state: u8, unack: usize, disconnecting: bool) {
        self.event(HostmodeEvent::LinkStatus {
            handle,
            status: DevLinkStatus {
                state,
                ax25_state: devices::hostmode::state_bits(state),
                unack,
                tries: 0,
                max_frame: Some(7),
                frack: Some(3),
                disconnecting,
            },
        });
    }

    fn closed(&self) -> Option<bool> {
        self.shared.lock().unwrap().closed
    }

    fn startup(&self) -> Startup {
        self.shared.lock().unwrap().startup.clone().unwrap()
    }
}

struct Station {
    core: CoreHandle,
    log: Vec<Event>,
    pending: Vec<Event>,
}

impl Station {
    fn new(s: Settings, ext: Arc<dyn paxcore::Extensions>) -> Station {
        Station { core: CoreHandle::spawn(s, ext, None), log: Vec::new(), pending: Vec::new() }
    }

    /// A station with a started link port 0.
    fn with_tnc(s: Settings, params: LinkParams) -> (Station, Tnc) {
        Station::with_tnc_ext(s, params, Arc::new(NoExtensions))
    }

    fn with_tnc_ext(
        s: Settings,
        params: LinkParams,
        ext: Arc<dyn paxcore::Extensions>,
    ) -> (Station, Tnc) {
        let mut st = Station::new(s, ext);
        let (open, tnc) = Tnc::new();
        st.cmd(Command::AddLinkPort { port: 0, open, params, saved: Vec::new() });
        st.wait("init", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Init, .. }));
        tnc.start();
        st.wait("ready", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Ready, .. }));
        (st, tnc)
    }

    fn cmd(&self, c: Command) {
        assert!(self.core.send(c));
    }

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

    fn wait_text(&mut self, channel: usize, kind: OutputKind, s: &str) {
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
                Event::Output { channel: c, kind: k, text } if *c == channel && *k == kind => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn connect_result(&mut self) -> (usize, Result<(), ConnectError>) {
        match self.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
            Event::ConnectResult { channel, result } => (channel, result),
            _ => unreachable!(),
        }
    }

    fn disconnected(&mut self, channel: usize) -> DisconnectReason {
        match self.wait(
            "disconnected",
            |e| matches!(e, Event::Disconnected { channel: c, .. } if *c == channel),
        ) {
            Event::Disconnected { reason, .. } => reason,
            _ => unreachable!(),
        }
    }
}

/// Connects channel 1 through the fake TNC: the device gives handle `handle`.
fn connect_out(a: &mut Station, tnc: &Tnc, handle: u16) {
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ".into(),
        path: "db0abc via db0xy".into(),
    });
    let HostmodeCommand::Connect { request, port, path, my_calls, .. } =
        tnc.expect("connect", |c| matches!(c, HostmodeCommand::Connect { .. }))
    else {
        unreachable!()
    };
    // the first radio port, the SSIDs of the own call, the path without VIA
    assert_eq!((port, path.as_str()), (1, "DB0ABC DB0XY"));
    assert_eq!(my_calls, ["DG1FAZ-1", "DG1FAZ-2"]);
    tnc.event(HostmodeEvent::ConnectResult { request, result: Ok((handle, "DG1FAZ-2".into())) });
    assert_eq!(a.connect_result(), (1, Ok(())));
    tnc.event(HostmodeEvent::Connected { handle, path: "DB0ABC DB0XY".into() });
    a.wait("connected", |e| matches!(e, Event::Connected { channel: 1, outgoing: true }));
}

#[test]
fn connect_data_disconnect() {
    let (mut a, tnc) = Station::with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    match a.wait("radio ports", |e| matches!(e, Event::RadioPorts { .. })) {
        Event::RadioPorts { port, device_name, ports, .. } => {
            assert_eq!((port, device_name.as_str()), (0, "TNC3"));
            assert_eq!(ports.len(), 2);
            assert_eq!(ports[1].id, "HM32");
        }
        _ => unreachable!(),
    }
    match a.wait("ready", |e| matches!(e, Event::PortStatus { .. })) {
        Event::PortStatus { text, info, .. } => {
            assert!(text.starts_with("Init - Öffnen"), "{text}");
            assert!(info.is_none());
        }
        _ => unreachable!(),
    }
    assert!(a.log.iter().any(|e| matches!(e,
        Event::PortStatus { status: DeviceStatus::Ready, text, info: Some(i), .. }
            if text == "Bereit" && i.id == "HM3")));
    assert_eq!(tnc.startup().own_calls, [vec!["DG1FAZ-1", "DG1FAZ-2"]]);

    connect_out(&mut a, &tnc, 3);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-2: Verbunden mit DB0ABC (via DB0XY)\n"));
    a.wait("channel info", |e| {
        matches!(e, Event::Channel(i) if i.status == ConnStatus::Connected && i.my_call == "DG1FAZ-2")
    });

    // data both ways; the SID of the other station is answered
    tnc.event(HostmodeEvent::Data { handle: 3, data: b"{FBB-7.0-ABFHM$}\rHallo\r".to_vec() });
    a.wait_text(1, OutputKind::Received, "Hallo\n");
    tnc.expect_data(3, b"{Paxon-3.7-?}\r");
    a.cmd(Command::SendText { channel: 1, text: "Antwort Grüße\n".into() });
    tnc.expect_data(3, b"Antwort Gr\xFC\xDFe\r");
    tnc.link_status(3, 6, 1);
    match a.wait("link status", |e| matches!(e, Event::LinkStatus { .. })) {
        Event::LinkStatus { channel, status } => {
            assert_eq!(channel, 1);
            assert_eq!((status.state, status.unack, status.frack), (7, 1, Some(3)));
            assert_eq!(status.state_text(), "polling");
        }
        _ => unreachable!(),
    }

    // first level: only when everything has been acknowledged
    a.cmd(Command::Disconnect { channel: 1 });
    let early = tnc.quiet(Duration::from_millis(700));
    assert!(!early.iter().any(|c| matches!(c, HostmodeCommand::Disconnect { .. })), "{early:?}");
    tnc.link_status(3, 4, 0);
    assert_eq!(
        tnc.expect("disconnect", |c| matches!(c, HostmodeCommand::Disconnect { .. })),
        HostmodeCommand::Disconnect { handle: 3, level: DiscLevel::End }
    );
    a.wait(
        "disconnecting",
        |e| matches!(e, Event::Channel(i) if i.status == ConnStatus::Disconnecting),
    );
    // second level: at once
    a.cmd(Command::Disconnect { channel: 1 });
    assert_eq!(
        tnc.expect("disconnect", |c| matches!(c, HostmodeCommand::Disconnect { .. })),
        HostmodeCommand::Disconnect { handle: 3, level: DiscLevel::Cancel }
    );
    // the TNC names the station
    tnc.event(HostmodeEvent::Disconnected {
        handle: 3,
        reason: Reason::Normal,
        path: Some("DB0ABC".into()),
    });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-2: Getrennt von DB0ABC\n\n"));

    // through the second radio port; the TNC has no channel free
    a.cmd(Command::ConnectRadio {
        channel: Some(2),
        port: 0,
        radio: 2,
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    let HostmodeCommand::Connect { request, port, my_calls, .. } =
        tnc.expect("connect", |c| matches!(c, HostmodeCommand::Connect { .. }))
    else {
        unreachable!()
    };
    assert_eq!((port, my_calls), (2, vec!["DG1FAZ-1".to_string()]));
    tnc.event(HostmodeEvent::ConnectResult {
        request,
        result: Err(devices::hostmode::ConnectError::NoFreeChannel),
    });
    assert_eq!(a.connect_result(), (2, Err(ConnectError::NoFreeChannel)));
    a.wait("channel 2 free", |e| {
        matches!(e, Event::Channel(i) if i.channel == 2 && i.status == ConnStatus::Disconnected)
    });

    // the third disconnect ends the connection at once
    connect_out(&mut a, &tnc, 4);
    for _ in 0..3 {
        a.cmd(Command::Disconnect { channel: 1 });
    }
    tnc.expect("kill", |c| {
        matches!(c, HostmodeCommand::Disconnect { handle: 4, level: DiscLevel::Kill })
    });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    // the device's own report of the killed link changes nothing
    tnc.event(HostmodeEvent::Disconnected { handle: 4, reason: Reason::Normal, path: None });

    a.core.shutdown(false);
    assert_eq!(tnc.closed(), Some(false));
}

#[test]
fn every_ssid_connected() {
    let (mut a, tnc) = Station::with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    // DG1FAZ-2 is connected to DB0ABC: only DG1FAZ-1 is left
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    let HostmodeCommand::Connect { my_calls, request, .. } =
        tnc.expect("connect", |c| matches!(c, HostmodeCommand::Connect { .. }))
    else {
        unreachable!()
    };
    assert_eq!(my_calls, ["DG1FAZ-1"]);
    tnc.event(HostmodeEvent::ConnectResult { request, result: Ok((5, "DG1FAZ-1".into())) });
    assert_eq!(a.connect_result(), (2, Ok(())));
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    assert_eq!(a.connect_result(), (3, Err(ConnectError::NoSsid)));
}

#[test]
fn incoming_accept_and_refuse() {
    let mut s = settings("DB0TST", &[0]);
    s.channels = 1;
    s.greeting = "Willkommen\n".into();
    let (mut b, tnc) = Station::with_tnc(s.clone(), LinkParams::default());

    tnc.event(HostmodeEvent::Incoming {
        handle: 5,
        path: "DG1FAZ DB0XY".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
    });
    assert_eq!(
        tnc.expect("accept", |c| matches!(c, HostmodeCommand::Accept { .. })),
        HostmodeCommand::Accept { handle: 5 }
    );
    b.wait("connected", |e| matches!(e, Event::Connected { channel: 1, outgoing: false }));
    // SID and greeting
    let sent = tnc.expect_data(5, b"Willkommen\r");
    assert!(sent.starts_with(b"{Paxon-3.7-?}\r"), "{sent:?}");
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Verbunden mit DG1FAZ (via DB0XY)\n"));

    // no channel left: the station is told and refused
    tnc.event(HostmodeEvent::Incoming {
        handle: 6,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
    });
    assert_eq!(
        tnc.expect("refuse", |c| matches!(c, HostmodeCommand::Refuse { .. })),
        HostmodeCommand::Refuse {
            handle: 6,
            how: Refusal::Busy { text: b"<Paxon>: Alle Kan\xE4le sind belegt.\r".to_vec() }
        }
    );

    tnc.event(HostmodeEvent::Disconnected { handle: 5, reason: Reason::Normal, path: None });
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);

    // ignored and busy by the settings
    s.incoming = IncomingConnect::Ignore;
    b.cmd(Command::Settings(s.clone()));
    tnc.event(HostmodeEvent::Incoming {
        handle: 7,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
    });
    assert_eq!(
        tnc.expect("refuse", |c| matches!(c, HostmodeCommand::Refuse { .. })),
        HostmodeCommand::Refuse { handle: 7, how: Refusal::Ignore }
    );
    s.incoming = IncomingConnect::Busy;
    b.cmd(Command::Settings(s));
    tnc.event(HostmodeEvent::Incoming {
        handle: 8,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
    });
    assert!(matches!(
        tnc.expect("refuse", |c| matches!(c, HostmodeCommand::Refuse { .. })),
        HostmodeCommand::Refuse { handle: 8, how: Refusal::Busy { .. } }
    ));
    // the refused stations never had a connection
    let connected = b.log.iter().filter(|e| matches!(e, Event::Connected { .. })).count();
    assert_eq!(connected, 1);
}

/// Remote command "//echo" answers.
struct Echo;

impl paxcore::RemoteCommands for Echo {
    fn command(&mut self, line: &[u8], io: &mut paxcore::ProtocolIo) {
        if line.starts_with(b"//echo ") {
            let mut r = b"<Paxon>: ".to_vec();
            r.extend_from_slice(&line[7..]);
            io.send(&r);
        }
    }
}

struct EchoExt;

impl paxcore::Extensions for EchoExt {
    fn remote_commands(
        &self,
        _: &paxcore::ConnectionInfo,
    ) -> Option<Box<dyn paxcore::RemoteCommands>> {
        Some(Box::new(Echo))
    }
}

#[test]
fn remote_commands_after_receive_idle() {
    let mut s = settings("DB0TST", &[0]);
    s.send_sid = false;
    let (mut b, tnc) =
        Station::with_tnc_ext(s, LinkParams { remote_after_idle: true }, Arc::new(EchoExt));
    tnc.event(HostmodeEvent::Incoming {
        handle: 2,
        path: "DG1FAZ".into(),
        my_call: "DB0TST".into(),
        connect_text: false,
    });
    b.wait("connected", |e| matches!(e, Event::Connected { .. }));
    // data the TNC had before: no remote commands yet
    tnc.event(HostmodeEvent::Data { handle: 2, data: b"//echo alt\r".to_vec() });
    b.wait_text(1, OutputKind::Info, "<Paxon>: Keine Auswertung von Fernsteuerbefehlen.");
    tnc.event(HostmodeEvent::ReceiveIdle { handle: 2 });
    tnc.event(HostmodeEvent::Data { handle: 2, data: b"//echo neu\r".to_vec() });
    let sent = tnc.expect_data(2, b"<Paxon>: neu\r");
    assert!(!sent.windows(3).any(|w| w == b"alt"));
}

#[test]
fn device_reports_disconnect_in_progress() {
    let (mut a, tnc) = Station::with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    a.wait("connected", |e| matches!(e, Event::Channel(i) if i.status == ConnStatus::Connected));
    // the other station ends the link; the device reports the teardown first
    tnc.link_status_disc(3, 4, 0, true);
    a.wait(
        "disconnecting",
        |e| matches!(e, Event::Channel(i) if i.status == ConnStatus::Disconnecting),
    );
    tnc.event(HostmodeEvent::Disconnected { handle: 3, reason: Reason::Normal, path: None });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
}

#[test]
fn link_failure_and_device_end() {
    let (mut a, tnc) = Station::with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    tnc.event(HostmodeEvent::FrameReject { handle: 3, text: "FRAME REJECT 01 02 03".into() });
    a.wait_text(1, OutputKind::Info, "Frame Reject (FRAME REJECT 01 02 03)");
    tnc.event(HostmodeEvent::Disconnected { handle: 3, reason: Reason::LinkFailure, path: None });
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    assert!(
        a.text(1, OutputKind::Status)
            .contains("DG1FAZ-2: Verbindungsfehler. Getrennt von DB0ABC (via DB0XY)")
    );

    // the device ends after an error while a connect waits and a link is up
    connect_out(&mut a, &tnc, 4);
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    tnc.expect("connect", |c| matches!(c, HostmodeCommand::Connect { .. }));
    tnc.event(HostmodeEvent::Device(DeviceEvent::Status {
        status: DevStatus::Error,
        text: "Schnittstelle weg".into(),
    }));
    tnc.event(HostmodeEvent::Device(DeviceEvent::Closed));
    a.wait("error", |e| {
        matches!(e, Event::PortStatus { status: DeviceStatus::Error, text, .. }
            if text == "Fehler - Schnittstelle weg")
    });
    assert_eq!(a.connect_result(), (2, Err(ConnectError::DeviceError)));
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    assert_eq!(a.connect_result(), (1, Err(ConnectError::DeviceError)));
}

#[test]
fn monitor_and_ui() {
    let mut s = settings("DG1FAZ", &[0]);
    let (mut a, tnc) = Station::with_tnc(s.clone(), LinkParams::default());
    tnc.event(HostmodeEvent::Monitor(MonitorFrame {
        port: 1,
        src: "DB0ABC".into(),
        dest: "CQ".into(),
        kind: devices::hostmode::FrameType::Ui,
        command: true,
        text: b"Bake\r".to_vec(),
        ..MonitorFrame::default()
    }));
    a.wait_text(0, OutputKind::MonitorRx, "[001: DB0ABC > CQ UI^]\n");
    a.wait_text(0, OutputKind::MonitorText, "Bake\n");
    tnc.event(HostmodeEvent::LocalMonitor {
        title: "[TNC COM3, 38400: Init]".into(),
        text: "  K: ok\r".into(),
    });
    a.wait_text(0, OutputKind::MonitorLocal, "\n[TNC COM3, 38400: Init]\n  K: ok\n");

    // monitor and own calls go to the device when they change
    s.monitor = paxcore::monitor_flags::STATUS;
    s.my_calls.push(MyCall::new("DB0TST", &[0, 3]));
    s.ui_port = Some(0);
    s.ui_destination = "CQ DB0XY".into();
    s.ui_my_call = "DG1FAZ".into();
    a.cmd(Command::Settings(s.clone()));
    assert_eq!(
        tnc.expect("own calls", |c| matches!(c, HostmodeCommand::OwnCalls(_))),
        HostmodeCommand::OwnCalls(vec![
            vec!["DG1FAZ".into()],
            vec!["DB0TST".into(), "DB0TST-3".into()]
        ])
    );
    assert_eq!(
        tnc.expect("monitor", |c| matches!(c, HostmodeCommand::Monitor(_))),
        HostmodeCommand::Monitor(paxcore::monitor_flags::STATUS)
    );
    a.cmd(Command::SendText { channel: 0, text: "Hallo alle\n".into() });
    assert_eq!(
        tnc.expect("ui", |c| matches!(c, HostmodeCommand::SendUi { .. })),
        HostmodeCommand::SendUi {
            port: 1,
            dest: "CQ DB0XY".into(),
            my_call: "DG1FAZ".into(),
            text: b"Hallo alle\r".to_vec(),
        }
    );
    // the stored UI port names a radio port of the device
    s.ui_port = None;
    s.ui_radio = "HM32".into();
    a.cmd(Command::Settings(s));
    a.cmd(Command::SendText { channel: 0, text: "Port 2\n".into() });
    assert_eq!(
        tnc.expect("ui on port 2", |c| matches!(c, HostmodeCommand::SendUi { .. })),
        HostmodeCommand::SendUi {
            port: 2,
            dest: "CQ DB0XY".into(),
            my_call: "DG1FAZ".into(),
            text: b"Port 2\r".to_vec(),
        }
    );
    a.cmd(Command::SetInitCommands { port: 0, lines: vec!["K".into()] });
    tnc.expect("init", |c| matches!(c, HostmodeCommand::InitCommands(_)));
    a.cmd(Command::SetDeinitCommands { port: 0, lines: vec!["Y 0".into()] });
    assert_eq!(
        tnc.expect("deinit", |c| matches!(c, HostmodeCommand::DeinitCommands(_))),
        HostmodeCommand::DeinitCommands(vec!["Y 0".into()])
    );
}

#[test]
fn links_kept_across_restart() {
    let (mut a, tnc) = Station::with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    // a second link still being set up is not kept
    a.cmd(Command::Connect {
        channel: None,
        port: 0,
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    let HostmodeCommand::Connect { request, .. } =
        tnc.expect("connect", |c| matches!(c, HostmodeCommand::Connect { .. }))
    else {
        unreachable!()
    };
    tnc.event(HostmodeEvent::ConnectResult { request, result: Ok((6, "DG1FAZ-1".into())) });
    assert_eq!(a.connect_result(), (2, Ok(())));
    // data typed before the end still goes to the device
    a.cmd(Command::SendText { channel: 1, text: "zuletzt\n".into() });

    let events = std::mem::replace(
        &mut a.core,
        CoreHandle::spawn(Settings::default(), Arc::new(NoExtensions), None),
    )
    .shutdown(true);
    tnc.expect_data(3, b"zuletzt\r");
    assert_eq!(tnc.closed(), Some(true));
    let saved: Vec<SavedLink> = events
        .iter()
        .find_map(|e| match e {
            Event::LinksSaved(v) => Some(v.clone()),
            _ => None,
        })
        .expect("links saved");
    assert_eq!(saved.len(), 1);
    let s = &saved[0];
    assert_eq!(
        (s.port, s.handle, s.channel, s.my_call.as_str(), s.path.as_str()),
        (0, 3, 1, "DG1FAZ-2", "DB0ABC DB0XY")
    );
    assert!(s.l2.is_empty() && s.outgoing);
    assert!(!events.iter().any(|e| matches!(e, Event::Disconnected { channel: 1, .. })));

    // the next start: the device gets the link, the connection is there at once
    let mut a2 = Station::new(settings("DG1FAZ", &[1, 2]), Arc::new(NoExtensions));
    let (open, tnc2) = Tnc::new();
    a2.cmd(Command::AddLinkPort {
        port: 0,
        open,
        params: LinkParams::default(),
        saved: saved.clone(),
    });
    a2.wait("restored", |e| {
        matches!(e, Event::Channel(i) if i.status == ConnStatus::Connected && i.call == "DB0ABC" && i.channel == 1)
    });
    assert_eq!(
        tnc2.startup().restored,
        [RestoredLink { handle: 3, path: "DB0ABC DB0XY".into(), my_call: "DG1FAZ-2".into() }]
    );
    assert!(!a2.log.iter().any(|e| matches!(e, Event::Connected { .. })));
    tnc2.start();
    tnc2.event(HostmodeEvent::Data { handle: 3, data: b"weiter\r".to_vec() });
    a2.wait_text(1, OutputKind::Received, "weiter\n");
    a2.cmd(Command::SendText { channel: 1, text: "auch hier\n".into() });
    tnc2.expect_data(3, b"auch hier\r");
    // the TNC no longer has it
    tnc2.event(HostmodeEvent::Disconnected { handle: 3, reason: Reason::LinkFailure, path: None });
    assert_eq!(a2.disconnected(1), DisconnectReason::LinkFailure);
}
