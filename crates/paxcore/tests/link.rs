//! A core with a link port (hostmode TNC, FlexNet) driven by a fake device: the test plays
//! the device, sends its events and checks the commands the core gives it.
//!
//! The core has no thread and runs on a virtual clock ([`TestNet`]); the fake device hands
//! its events to the core when the test steps the net.

mod common;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Station, TIMEOUT, settings};
use devices::hostmode::{DiscLevel, LinkStatus as DevLinkStatus, MonitorFrame, Reason, Refusal};
use devices::{Detail, DeviceEvent, DeviceStatus as DevStatus};
use paxcore::RadioId;
use paxcore::testing::{CH1, TestNet, ch};
use paxcore::{
    ChannelNo, Command, ConnStatus, ConnectError, DeviceStatus, DisconnectReason, Event,
    IncomingConnect, LinkCommand, LinkDevice, LinkEvent, LinkParams, LinkSink, MyCall,
    NoExtensions, OutputKind, RadioPort, RestoredLink, Settings, Startup,
};
use paxcore::{LinkHandle, PortId};

/// The device side shared between the fake device and the test.
#[derive(Default)]
struct Shared {
    sink: Option<LinkSink>,
    startup: Option<Startup>,
    closed: Option<bool>,
}

struct FakeDevice {
    commands: Sender<LinkCommand>,
    shared: Arc<Mutex<Shared>>,
}

impl LinkDevice for FakeDevice {
    fn command(&self, command: LinkCommand) -> bool {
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
    net: TestNet,
    commands: Receiver<LinkCommand>,
    shared: Arc<Mutex<Shared>>,
}

impl Tnc {
    /// The opener for the link port and the test's end.
    fn new(net: &TestNet) -> (paxcore::LinkOpener, Tnc) {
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
        (open, Tnc { net: net.clone(), commands: rx, shared })
    }

    /// Whether the core has started the device.
    fn is_open(&self) -> bool {
        self.net.settle();
        self.shared.lock().unwrap().startup.is_some()
    }

    /// An event of the device: the core takes it when the net settles next.
    fn event(&self, e: LinkEvent) {
        assert!(self.is_open(), "the device is started");
        let g = self.shared.lock().unwrap();
        assert!(g.sink.as_ref().expect("device open").send(e));
    }

    /// The start of a device: Init, Opened, its radio ports, Ready.
    fn start(&self) {
        self.event(LinkEvent::Device(DeviceEvent::Status {
            status: DevStatus::Init,
            detail: Detail::OpeningPort,
        }));
        self.event(LinkEvent::Device(DeviceEvent::Opened {
            radio_name: "TNC3".into(),
            radio_id: "HM3".into(),
        }));
        self.event(LinkEvent::Info {
            device_name: "TNC3".into(),
            version: "TheFirmware 2.7".into(),
            ports: vec![
                RadioPort {
                    name: "TNC3 Port 1".into(),
                    handle: RadioId::Port(1),
                    id: "HM31".into(),
                },
                RadioPort {
                    name: "TNC3 Port 2".into(),
                    handle: RadioId::Port(2),
                    id: "HM32".into(),
                },
            ],
            pactor_channel: None,
        });
        self.event(LinkEvent::Device(DeviceEvent::Status {
            status: DevStatus::Ready,
            detail: Detail::None,
        }));
    }

    /// The next command the core gives the device that `f` accepts; others are skipped.
    fn expect(&self, what: &str, f: impl Fn(&LinkCommand) -> bool) -> LinkCommand {
        let mut seen = Vec::new();
        let mut found = None;
        self.net.run_until(TIMEOUT, || {
            while found.is_none()
                && let Ok(c) = self.commands.try_recv()
            {
                if f(&c) {
                    found = Some(c);
                } else {
                    seen.push(c);
                }
            }
            found.is_some()
        });
        found.unwrap_or_else(|| panic!("timeout waiting for {what}; commands: {seen:#?}"))
    }

    /// The data sent on a link until it contains `s`.
    fn expect_data(&self, handle: u16, s: &[u8]) -> Vec<u8> {
        let mut all = Vec::new();
        while !all.windows(s.len()).any(|w| w == s) {
            match self.expect("data", |c| matches!(c, LinkCommand::Send { .. })) {
                LinkCommand::Send { handle: h, data } if h == handle => {
                    all.extend_from_slice(&data)
                }
                c => panic!("data for another link: {c:?}"),
            }
        }
        all
    }

    /// The commands the core gives the device while the virtual time `d` passes.
    fn during(&self, d: Duration) -> Vec<LinkCommand> {
        self.net.advance(d);
        self.commands.try_iter().collect()
    }

    fn link_status(&self, handle: u16, state: u8, unack: usize) {
        self.link_status_disc(handle, state, unack, false);
    }

    fn link_status_disc(&self, handle: u16, state: u8, unack: usize, disconnecting: bool) {
        self.event(LinkEvent::LinkStatus {
            handle,
            status: DevLinkStatus {
                state,
                ax25_state: devices::hostmode::state_bits(state),
                unack,
                tries: 0,
                max_frame: Some(7),
                frack: Some(3),
                disconnecting,
                window: None,
            },
        });
    }

    fn closed(&self) -> Option<bool> {
        self.shared.lock().unwrap().closed
    }

    fn startup(&self) -> Startup {
        assert!(self.is_open(), "the device is started");
        self.shared.lock().unwrap().startup.clone().unwrap()
    }
}

/// A station with a started link port 0.
fn with_tnc(s: Settings, params: LinkParams) -> (Station, Tnc) {
    with_tnc_ext(s, params, Arc::new(NoExtensions))
}

fn with_tnc_ext(
    s: Settings,
    params: LinkParams,
    ext: Arc<dyn paxcore::Extensions>,
) -> (Station, Tnc) {
    let net = TestNet::new();
    let mut st = Station::new(&net, s, ext);
    let (open, tnc) = Tnc::new(&net);
    st.cmd(st.core.devices().add_link_port(PortId(0), open, params, Vec::new()));
    st.wait("init", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Init, .. }));
    tnc.start();
    st.wait("ready", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Ready, .. }));
    (st, tnc)
}

/// A device that panics while it starts: the port shows an error instead of `Init` for ever.
#[test]
fn a_panicking_link_opener_fails_the_port() {
    let net = TestNet::new();
    let mut st = Station::new(&net, settings("DG1FAZ", &[1, 2]), Arc::new(NoExtensions));
    let open: paxcore::LinkOpener = Box::new(|_, _| panic!("device start"));
    st.cmd(st.core.devices().add_link_port(PortId(0), open, LinkParams::default(), Vec::new()));
    st.wait("error", |e| matches!(e, Event::PortStatus { status: DeviceStatus::Error, .. }));
}

fn connect_result(a: &mut Station) -> (usize, Result<(), ConnectError>) {
    match a.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
        Event::ConnectResult { channel, result, .. } => (channel.map_or(0, ChannelNo::get), result),
        _ => unreachable!(),
    }
}

/// Connects channel 1 through the fake TNC: the device gives handle `handle`.
fn connect_out(a: &mut Station, tnc: &Tnc, handle: u16) {
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "db0abc via db0xy".into(),
    });
    let LinkCommand::Connect { request, port, path, my_calls, .. } =
        tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }))
    else {
        unreachable!()
    };
    // the first radio port, the SSIDs of the own call, the path without VIA
    assert_eq!((port, path.as_str()), (RadioId::Port(1), "DB0ABC DB0XY"));
    assert_eq!(my_calls, ["DG1FAZ-1", "DG1FAZ-2"]);
    tnc.event(LinkEvent::ConnectResult { request, result: Ok((handle, "DG1FAZ-2".into())) });
    assert_eq!(connect_result(a), (1, Ok(())));
    tnc.event(LinkEvent::Connected { handle, path: "DB0ABC DB0XY".into() });
    a.wait("connected", |e| matches!(e, Event::Connected { channel: CH1, outgoing: true }));
}

#[test]
fn connect_data_disconnect() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    match a.wait("radio ports", |e| matches!(e, Event::RadioPorts { .. })) {
        Event::RadioPorts { port, device_name, ports, .. } => {
            assert_eq!((port, device_name.as_str()), (PortId(0), "TNC3"));
            assert_eq!(ports.len(), 2);
            assert_eq!(ports[1].id, "HM32");
        }
        _ => unreachable!(),
    }
    match a.wait("ready", |e| matches!(e, Event::PortStatus { .. })) {
        Event::PortStatus { detail, info, .. } => {
            assert_eq!(detail, "opening the port");
            assert!(info.is_none());
        }
        _ => unreachable!(),
    }
    assert!(a.log.iter().any(|e| matches!(e,
        Event::PortStatus { status: DeviceStatus::Ready, detail, info: Some(i), .. }
            if detail.is_empty() && i.id == "HM3")));
    assert_eq!(tnc.startup().own_calls, [vec!["DG1FAZ-1", "DG1FAZ-2"]]);

    connect_out(&mut a, &tnc, 3);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-2: Verbunden mit DB0ABC (via DB0XY)\n"));
    a.wait("channel info", |e| {
        matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected && i.my_call == "DG1FAZ-2")
    });

    // data both ways; the SID of the other station is answered
    tnc.event(LinkEvent::Data { handle: 3, data: b"{FBB-7.0-ABFHM$}\rHallo\r".to_vec() });
    a.wait_text(1, OutputKind::Received, "Hallo\n");
    tnc.expect_data(3, b"{Paxon-3.7-?}\r");
    a.cmd(Command::SendText { channel: ch(1), text: "Antwort Grüße\n".into() });
    tnc.expect_data(3, b"Antwort Gr\xFC\xDFe\r");
    tnc.link_status(3, 6, 1);
    match a.wait("link status", |e| matches!(e, Event::LinkStatus { .. })) {
        Event::LinkStatus { channel, status } => {
            assert_eq!(channel, 1);
            assert_eq!(status.flags.phase, paxcore::LinkPhase::Polling);
            assert_eq!((status.unack, status.frack), (1, Some(3)));
            assert_eq!(status.state_text(), "polling");
        }
        _ => unreachable!(),
    }

    // first level: only when everything has been acknowledged
    a.cmd(Command::Disconnect { channel: ch(1) });
    let early = tnc.during(Duration::from_secs(60));
    assert!(!early.iter().any(|c| matches!(c, LinkCommand::Disconnect { .. })), "{early:?}");
    tnc.link_status(3, 4, 0);
    assert_eq!(
        tnc.expect("disconnect", |c| matches!(c, LinkCommand::Disconnect { .. })),
        LinkCommand::Disconnect { handle: 3, level: DiscLevel::End }
    );
    a.wait(
        "disconnecting",
        |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Disconnecting),
    );
    // second level: at once
    a.cmd(Command::Disconnect { channel: ch(1) });
    assert_eq!(
        tnc.expect("disconnect", |c| matches!(c, LinkCommand::Disconnect { .. })),
        LinkCommand::Disconnect { handle: 3, level: DiscLevel::Cancel }
    );
    // the TNC names the station
    tnc.event(LinkEvent::Disconnected {
        handle: 3,
        reason: Reason::Normal,
        path: Some("DB0ABC".into()),
    });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-2: Getrennt von DB0ABC\n\n"));

    // through the second radio port; the TNC has no channel free
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: Some(ch(2)),
        port: PortId(0),
        radio: Some(RadioId::Port(2)),
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    let LinkCommand::Connect { request, port, my_calls, .. } =
        tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }))
    else {
        unreachable!()
    };
    assert_eq!((port, my_calls), (RadioId::Port(2), vec!["DG1FAZ-1".to_string()]));
    tnc.event(LinkEvent::ConnectResult {
        request,
        result: Err(devices::hostmode::ConnectError::NoFreeChannel),
    });
    assert_eq!(connect_result(&mut a), (2, Err(ConnectError::NoFreeChannel)));
    a.wait("channel 2 free", |e| {
        matches!(e, Event::Channel { info: i } if i.channel == 2 && i.status == ConnStatus::Disconnected)
    });

    // the third disconnect ends the connection at once
    connect_out(&mut a, &tnc, 4);
    for _ in 0..3 {
        a.cmd(Command::Disconnect { channel: ch(1) });
    }
    tnc.expect("kill", |c| {
        matches!(c, LinkCommand::Disconnect { handle: 4, level: DiscLevel::Kill })
    });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    // the device's own report of the killed link changes nothing
    tnc.event(LinkEvent::Disconnected { handle: 4, reason: Reason::Normal, path: None });

    a.core.shutdown(false);
    assert_eq!(tnc.closed(), Some(false));
}

#[test]
fn every_ssid_connected() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    // DG1FAZ-2 is connected to DB0ABC: only DG1FAZ-1 is left
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    let LinkCommand::Connect { my_calls, request, .. } =
        tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }))
    else {
        unreachable!()
    };
    assert_eq!(my_calls, ["DG1FAZ-1"]);
    tnc.event(LinkEvent::ConnectResult { request, result: Ok((5, "DG1FAZ-1".into())) });
    assert_eq!(connect_result(&mut a), (2, Ok(())));
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    assert_eq!(connect_result(&mut a), (3, Err(ConnectError::NoSsid)));
}

#[test]
fn incoming_accept_and_refuse() {
    let mut s = settings("DB0TST", &[0]);
    s.channels = 1;
    s.greeting = "Willkommen\n".into();
    let (mut b, tnc) = with_tnc(s.clone(), LinkParams::default());

    tnc.event(LinkEvent::Incoming {
        handle: 5,
        path: "DG1FAZ DB0XY".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
        radio: None,
    });
    assert_eq!(
        tnc.expect("accept", |c| matches!(c, LinkCommand::Accept { .. })),
        LinkCommand::Accept { handle: 5 }
    );
    b.wait("connected", |e| matches!(e, Event::Connected { channel: CH1, outgoing: false }));
    // SID and greeting
    let sent = tnc.expect_data(5, b"Willkommen\r");
    assert!(sent.starts_with(b"{Paxon-3.7-?}\r"), "{sent:?}");
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Verbunden mit DG1FAZ (via DB0XY)\n"));

    // no channel left: the station is told and refused
    tnc.event(LinkEvent::Incoming {
        handle: 6,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
        radio: None,
    });
    assert_eq!(
        tnc.expect("refuse", |c| matches!(c, LinkCommand::Refuse { .. })),
        LinkCommand::Refuse {
            handle: 6,
            how: Refusal::Busy { text: b"<Paxon>: Alle Kan\xE4le sind belegt.\r".to_vec() }
        }
    );

    tnc.event(LinkEvent::Disconnected { handle: 5, reason: Reason::Normal, path: None });
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);

    // ignored and busy by the settings
    s.incoming = IncomingConnect::Ignore;
    b.cmd(Command::Settings { settings: s.clone() });
    tnc.event(LinkEvent::Incoming {
        handle: 7,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
        radio: None,
    });
    assert_eq!(
        tnc.expect("refuse", |c| matches!(c, LinkCommand::Refuse { .. })),
        LinkCommand::Refuse { handle: 7, how: Refusal::Ignore }
    );
    s.incoming = IncomingConnect::Busy;
    b.cmd(Command::Settings { settings: s });
    tnc.event(LinkEvent::Incoming {
        handle: 8,
        path: "DL1ABC".into(),
        my_call: "DB0TST".into(),
        connect_text: true,
        radio: None,
    });
    assert!(matches!(
        tnc.expect("refuse", |c| matches!(c, LinkCommand::Refuse { .. })),
        LinkCommand::Refuse { handle: 8, how: Refusal::Busy { .. } }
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
    let (mut b, tnc) = with_tnc_ext(
        s,
        LinkParams { remote_after_idle: true, ..Default::default() },
        Arc::new(EchoExt),
    );
    tnc.event(LinkEvent::Incoming {
        handle: 2,
        path: "DG1FAZ".into(),
        my_call: "DB0TST".into(),
        connect_text: false,
        radio: None,
    });
    b.wait("connected", |e| matches!(e, Event::Connected { .. }));
    // data the TNC had before: no remote commands yet
    tnc.event(LinkEvent::Data { handle: 2, data: b"//echo alt\r".to_vec() });
    b.wait_text(1, OutputKind::Info, "<Paxon>: Keine Auswertung von Fernsteuerbefehlen.");
    tnc.event(LinkEvent::ReceiveIdle { handle: 2 });
    tnc.event(LinkEvent::Data { handle: 2, data: b"//echo neu\r".to_vec() });
    let sent = tnc.expect_data(2, b"<Paxon>: neu\r");
    assert!(!sent.windows(3).any(|w| w == b"alt"));
}

#[test]
fn device_reports_disconnect_in_progress() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    a.wait(
        "connected",
        |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected),
    );
    // the other station ends the link; the device reports the teardown first
    tnc.link_status_disc(3, 4, 0, true);
    a.wait(
        "disconnecting",
        |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Disconnecting),
    );
    tnc.event(LinkEvent::Disconnected { handle: 3, reason: Reason::Normal, path: None });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
}

#[test]
fn link_failure_and_device_end() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    tnc.event(LinkEvent::FrameReject { handle: 3, text: "FRAME REJECT 01 02 03".into() });
    a.wait_text(1, OutputKind::Info, "Frame Reject (FRAME REJECT 01 02 03)");
    tnc.event(LinkEvent::Disconnected { handle: 3, reason: Reason::LinkFailure, path: None });
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    assert!(
        a.text(1, OutputKind::Status)
            .contains("DG1FAZ-2: Verbindungsfehler. Getrennt von DB0ABC (via DB0XY)")
    );

    // the device ends after an error while a connect waits and a link is up
    connect_out(&mut a, &tnc, 4);
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }));
    tnc.event(LinkEvent::Device(DeviceEvent::Status {
        status: DevStatus::Error,
        detail: Detail::Text("Schnittstelle weg".into()),
    }));
    tnc.event(LinkEvent::Device(DeviceEvent::Closed));
    a.wait("error", |e| {
        matches!(e, Event::PortStatus { status: DeviceStatus::Error, detail, .. }
            if detail == "Schnittstelle weg")
    });
    assert_eq!(connect_result(&mut a), (2, Err(ConnectError::DeviceError)));
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    assert_eq!(connect_result(&mut a), (1, Err(ConnectError::DeviceError)));
}

#[test]
fn monitor_and_ui() {
    let mut s = settings("DG1FAZ", &[0]);
    let (mut a, tnc) = with_tnc(s.clone(), LinkParams::default());
    tnc.event(LinkEvent::Monitor(MonitorFrame {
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
    tnc.event(LinkEvent::LocalMonitor {
        title: "[TNC COM3, 38400: Init]".into(),
        text: "  K: ok\r".into(),
    });
    a.wait_text(0, OutputKind::MonitorLocal, "\n[TNC COM3, 38400: Init]\n  K: ok\n");

    // the filter of the monitor: the radio port of the TNC, and a callsign on it
    let frame = |port, src: &str| {
        LinkEvent::Monitor(MonitorFrame {
            port,
            src: src.into(),
            dest: "CQ".into(),
            kind: devices::hostmode::FrameType::Ui,
            text: format!("von {src}\r").into_bytes(),
            ..MonitorFrame::default()
        })
    };
    s.monitor_radio = "HM32".into();
    s.monitor_calls = "DB0*".into();
    a.cmd(Command::Settings { settings: s.clone() });
    tnc.event(frame(1, "DB0ONE"));
    tnc.event(frame(2, "DL1TWO"));
    tnc.event(frame(2, "DB0TWO"));
    a.wait_text(0, OutputKind::MonitorText, "Bake\n\nvon DB0TWO\n");
    (s.monitor_radio, s.monitor_calls) = Default::default();

    // monitor and own calls go to the device when they change
    s.monitor = paxcore::monitor_flags::STATUS;
    s.my_calls.push(MyCall::new("DB0TST", &[0, 3]));
    s.ui_port = Some(PortId(0));
    s.ui_destination = "CQ DB0XY".into();
    s.ui_my_call = "DG1FAZ".into();
    a.cmd(Command::Settings { settings: s.clone() });
    assert_eq!(
        tnc.expect("own calls", |c| matches!(c, LinkCommand::OwnCalls(_))),
        LinkCommand::OwnCalls(vec![
            vec!["DG1FAZ".into()],
            vec!["DB0TST".into(), "DB0TST-3".into()]
        ])
    );
    assert_eq!(
        tnc.expect("monitor", |c| matches!(c, LinkCommand::Monitor(_))),
        LinkCommand::Monitor(paxcore::monitor_flags::STATUS)
    );
    a.cmd(Command::SendText { channel: ch(0), text: "Hallo alle\n".into() });
    assert_eq!(
        tnc.expect("ui", |c| matches!(c, LinkCommand::SendUi { .. })),
        LinkCommand::SendUi {
            port: RadioId::Port(1),
            dest: "CQ DB0XY".into(),
            my_call: "DG1FAZ".into(),
            text: b"Hallo alle\r".to_vec(),
        }
    );
    // the stored UI port names a radio port of the device
    s.ui_port = None;
    s.ui_radio = "HM32".into();
    a.cmd(Command::Settings { settings: s });
    a.cmd(Command::SendText { channel: ch(0), text: "Port 2\n".into() });
    assert_eq!(
        tnc.expect("ui on port 2", |c| matches!(c, LinkCommand::SendUi { .. })),
        LinkCommand::SendUi {
            port: RadioId::Port(2),
            dest: "CQ DB0XY".into(),
            my_call: "DG1FAZ".into(),
            text: b"Port 2\r".to_vec(),
        }
    );
    a.cmd(Command::SetInitCommands { port: PortId(0), lines: vec!["K".into()] });
    tnc.expect("init", |c| matches!(c, LinkCommand::InitCommands(_)));
    a.cmd(Command::SetDeinitCommands { port: PortId(0), lines: vec!["Y 0".into()] });
    assert_eq!(
        tnc.expect("deinit", |c| matches!(c, LinkCommand::DeinitCommands(_))),
        LinkCommand::DeinitCommands(vec!["Y 0".into()])
    );
}

#[test]
fn links_kept_across_restart() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    // a second link still being set up is not kept
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ-1".into(),
        path: "DB0XYZ".into(),
    });
    let LinkCommand::Connect { request, .. } =
        tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }))
    else {
        unreachable!()
    };
    tnc.event(LinkEvent::ConnectResult { request, result: Ok((6, "DG1FAZ-1".into())) });
    assert_eq!(connect_result(&mut a), (2, Ok(())));
    // data typed before the end still goes to the device
    a.cmd(Command::SendText { channel: ch(1), text: "zuletzt\n".into() });

    let events = a.shutdown(true);
    tnc.expect_data(3, b"zuletzt\r");
    assert_eq!(tnc.closed(), Some(true));
    let saved = Station::saved(&events);
    assert_eq!(saved.len(), 1);
    let s = &saved[0];
    assert_eq!(
        (s.port, s.handle, s.channel, s.my_call.as_str(), s.path.as_str()),
        (PortId(0), LinkHandle(3), Some(CH1), "DG1FAZ-2", "DB0ABC DB0XY")
    );
    assert!(s.l2.is_none() && s.outgoing);
    assert!(!events.iter().any(|e| matches!(e, Event::Disconnected { channel: CH1, .. })));

    // the next start: the device gets the link, the connection is there at once
    let net = a.net();
    let mut a2 = Station::new(&net, settings("DG1FAZ", &[1, 2]), Arc::new(NoExtensions));
    let (open, tnc2) = Tnc::new(&net);
    a2.cmd(a2.core.devices().add_link_port(PortId(0), open, LinkParams::default(), saved.clone()));
    a2.wait("restored", |e| {
        matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected && i.call == "DB0ABC" && i.channel == 1)
    });
    assert_eq!(
        tnc2.startup().restored,
        [RestoredLink { handle: 3, path: "DB0ABC DB0XY".into(), my_call: "DG1FAZ-2".into() }]
    );
    assert!(!a2.log.iter().any(|e| matches!(e, Event::Connected { .. })));
    tnc2.start();
    // a PTC whose Pactor channel it is: the restored link is a Pactor link
    tnc2.event(LinkEvent::Info {
        device_name: "PTC-II".into(),
        version: String::new(),
        ports: Vec::new(),
        pactor_channel: Some(3),
    });
    a2.wait("pactor", |e| matches!(e, Event::Channel { info: i } if i.channel == 1 && i.pactor));
    tnc2.event(LinkEvent::Data { handle: 3, data: b"weiter\r".to_vec() });
    a2.wait_text(1, OutputKind::Received, "weiter\n");
    a2.cmd(Command::SendText { channel: ch(1), text: "auch hier\n".into() });
    tnc2.expect_data(3, b"auch hier\r");
    // the TNC no longer has it
    tnc2.event(LinkEvent::Disconnected { handle: 3, reason: Reason::LinkFailure, path: None });
    assert_eq!(a2.disconnected(1), DisconnectReason::LinkFailure);
}

/// A device that needs more of its data at hand gets more: so many frames may wait there. How its
/// modem receives reaches who asks, and the test signal the device.
#[test]
fn a_modem_with_a_window_of_its_own() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    connect_out(&mut a, &tnc, 3);
    let status = |unack, window| {
        tnc.event(LinkEvent::LinkStatus {
            handle: 3,
            status: DevLinkStatus {
                state: 4,
                ax25_state: 0,
                unack,
                tries: 0,
                max_frame: None,
                frack: None,
                disconnecting: false,
                window,
            },
        });
    };
    let sent = |tnc: &Tnc| -> usize {
        let commands = tnc.during(Duration::from_secs(1));
        let len = |c: &LinkCommand| match c {
            LinkCommand::Send { data, .. } => data.len().div_ceil(256),
            _ => 0,
        };
        commands.iter().map(len).sum()
    };
    status(0, Some(40));
    tnc.during(Duration::from_secs(1));
    a.cmd(Command::SendText { channel: ch(1), text: "0123456\n".repeat(32 * 100) });
    let first = sent(&tnc);
    assert!((30..=41).contains(&first), "{first}");
    status(first, Some(40));
    assert!(sent(&tnc) <= 1);
    status(0, Some(4));
    // never less than with other devices
    assert_eq!(sent(&tnc), 8);

    let stats = paxcore::SignalStats { level: -12, frames: 3, ..Default::default() };
    tnc.event(LinkEvent::Device(DeviceEvent::Signal(stats.clone())));
    let request = paxcore::RequestId(9);
    a.cmd(Command::SignalStats { request, port: PortId(0) });
    match a.wait("signal", |e| matches!(e, Event::SignalStats { .. })) {
        Event::SignalStats { stats: told, .. } => assert_eq!(told, Some(stats)),
        _ => unreachable!(),
    }
    // it is no soundmodem
    a.cmd(Command::Waterfall { request, port: PortId(0), from: 0 });
    a.wait("no lines", |e| matches!(e, Event::Waterfall { lines: None, .. }));
    let signal = paxcore::TestSignal::Alternating;
    a.cmd(Command::TestSignal { port: PortId(0), signal, seconds: 60 });
    tnc.expect("test signal", |c| *c == LinkCommand::TestSignal(60));
}

/// A modem that is an extension is asked how it stands; of another device there is nothing to tell.
#[test]
fn the_view_of_a_modem() {
    let ask = |a: &mut Station, id| {
        let request = paxcore::RequestId(id);
        a.cmd(Command::ModemView { request, port: PortId(0) });
    };
    let told =
        |a: &mut Station| match a.wait("modem view", |e| matches!(e, Event::ModemView { .. })) {
            Event::ModemView { request, view, .. } => (request.0, view),
            _ => unreachable!(),
        };
    let params = LinkParams { views: true, ..Default::default() };
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[3]), params);
    ask(&mut a, 5);
    tnc.expect("view", |c| *c == LinkCommand::View { request: 5 });
    let view = paxcore::ModemView { width: "500".into(), ..Default::default() };
    tnc.event(LinkEvent::View { request: 5, view: Box::new(view.clone()) });
    assert_eq!(told(&mut a), (5, Some(Box::new(view))));

    let (mut a, _tnc) = with_tnc(settings("DG1FAZ", &[3]), LinkParams::default());
    ask(&mut a, 6);
    assert_eq!(told(&mut a), (6, None));
}

/// The device sends its own pings where it can; the core measures the time.
#[test]
fn a_device_with_pings_of_its_own() {
    let ping = |a: &Station, id, path: &str| {
        let (request, port) = (paxcore::RequestId(id), PortId(0));
        a.cmd(Command::Ping { request, port, my_call: "DG1FAZ".into(), path: path.into() });
    };
    let result =
        |a: &mut Station| match a.wait("ping result", |e| matches!(e, Event::PingResult { .. })) {
            Event::PingResult { request, ms, error } => (request.0, ms, error),
            _ => unreachable!(),
        };
    let sent = |tnc: &Tnc| match tnc.expect("ping", |c| matches!(c, LinkCommand::Ping { .. })) {
        LinkCommand::Ping { request, my_call, path, .. } => (request, my_call, path),
        _ => unreachable!(),
    };
    let params = LinkParams { pings: true, ..Default::default() };
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[3, 5]), params);
    ping(&a, 1, "DB0ABC DB0XYZ");
    let (number, my_call, path) = sent(&tnc);
    assert_eq!((my_call.as_str(), path.as_str()), ("DG1FAZ-3", "DB0ABC DB0XYZ"));
    tnc.during(Duration::from_millis(2500));
    tnc.event(LinkEvent::Pinged { request: number + 7, result: Ok(true) });
    tnc.event(LinkEvent::Pinged { request: number, result: Ok(true) });
    let (id, ms, error) = result(&mut a);
    assert!(id == 1 && error.is_none() && ms.is_some_and(|ms| ms / 100 == 25), "{ms:?}");

    use devices::hostmode::ConnectError as DevError;
    let error = Some(ConnectError::DeviceError);
    for (told, error) in [(Ok(false), None), (Err(DevError::DeviceError), error)] {
        ping(&a, 2, "DB0ABC");
        tnc.event(LinkEvent::Pinged { request: sent(&tnc).0, result: told });
        assert_eq!(result(&mut a), (2, None, error));
    }
    // a device that says nothing, and one that goes
    ping(&a, 3, "DB0ABC");
    tnc.during(Duration::from_secs(90));
    assert_eq!(result(&mut a), (3, None, None));
    ping(&a, 4, "DB0ABC");
    sent(&tnc);
    a.cmd(Command::RemovePort { port: PortId(0) });
    assert_eq!(result(&mut a), (4, None, error));

    let (mut a, _tnc) = with_tnc(settings("DG1FAZ", &[1]), LinkParams::default());
    ping(&a, 5, "DB0ABC");
    assert_eq!(result(&mut a), (5, None, Some(ConnectError::NoDevice)));
}

/// Commands for a link device given before the core has started it reach it in order.
#[test]
fn commands_for_a_starting_link_device_wait_for_it() {
    let net = TestNet::new();
    let a = Station::new(&net, settings("DG1FAZ", &[1]), Arc::new(NoExtensions));
    let (open, tnc) = Tnc::new(&net);
    // the device takes its time to start
    a.core.hold_jobs(true);
    a.cmd(a.core.devices().add_link_port(PortId(0), open, LinkParams::default(), Vec::new()));
    a.cmd(Command::SetInitCommands { port: PortId(0), lines: vec!["T 30".into()] });
    a.cmd(Command::SetDeinitCommands { port: PortId(0), lines: vec!["T 20".into()] });
    net.advance(Duration::from_secs(5));
    assert!(!tnc.is_open() && tnc.commands.try_recv().is_err());
    assert!(a.core.run_job());
    tnc.expect("init commands", |c| matches!(c, LinkCommand::InitCommands(l) if l == &["T 30"]));
    tnc.expect(
        "deinit commands",
        |c| matches!(c, LinkCommand::DeinitCommands(l) if l == &["T 20"]),
    );
    a.core.shutdown(false);
    assert_eq!(tnc.closed(), Some(false));
}

#[test]
fn connect_the_device_does_not_answer() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    let start = a.net().elapsed();
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    let LinkCommand::Connect { request, .. } =
        tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }))
    else {
        unreachable!()
    };
    a.wait(
        "connecting",
        |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connecting),
    );
    // the device has 8 s to begin the connect, the core waits 30 s longer for its answer
    a.advance(Duration::from_secs(37));
    assert!(!a.log.iter().any(|e| matches!(e, Event::ConnectResult { .. })), "{:#?}", a.log);
    assert_eq!(connect_result(&mut a), (1, Err(ConnectError::DeviceTimeout)));
    let waited = a.net().elapsed() - start;
    assert!((Duration::from_secs(38)..=Duration::from_secs(39)).contains(&waited), "{waited:?}");
    // the channel is free again, without a disconnect text
    a.wait("channel free", |e| {
        matches!(e, Event::Channel { info: i } if i.channel == 1 && i.status == ConnStatus::Disconnected)
    });
    assert_eq!(a.text(1, OutputKind::Status), "");
    // the answer comes after all: the link is ended again
    tnc.event(LinkEvent::ConnectResult { request, result: Ok((3, "DG1FAZ-1".into())) });
    match tnc.expect("disconnect", |c| matches!(c, LinkCommand::Disconnect { .. })) {
        LinkCommand::Disconnect { handle, level } => {
            assert_eq!((handle, level), (3, DiscLevel::Cancel))
        }
        _ => unreachable!(),
    }
    assert!(!a.log.iter().any(|e| matches!(e, Event::Connected { .. })));
}

/// A connect given up on its channel (by another window, say) before the device has answered:
/// whoever asked for it hears that it has failed.
#[test]
fn a_connect_given_up_before_the_device_answers_has_a_result() {
    let (mut a, tnc) = with_tnc(settings("DG1FAZ", &[1, 2]), LinkParams::default());
    let request = paxcore::RequestId(7);
    a.cmd(Command::Connect {
        request,
        channel: None,
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0ABC".into(),
    });
    tnc.expect("connect", |c| matches!(c, LinkCommand::Connect { .. }));
    a.cmd(Command::Disconnect { channel: CH1 });
    a.disconnected(1);
    a.advance(Duration::from_secs(60));
    let results: Vec<_> = a
        .log
        .iter()
        .filter_map(|e| match e {
            Event::ConnectResult { request, channel, result } => {
                Some((*request, *channel, *result))
            }
            _ => None,
        })
        .collect();
    assert_eq!(results, [(request, Some(CH1), Err(ConnectError::DeviceTimeout))]);
}
