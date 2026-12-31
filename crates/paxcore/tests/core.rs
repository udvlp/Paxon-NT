//! Two cores connected through a loopback port: connect, text both ways, disconnect, refused
//! connects, link failure, monitor, several channels, links kept across a restart.
//!
//! The cores have no threads and run on a virtual clock ([`TestNet`]): a test steps them
//! until it has seen what it waits for, so nothing depends on how fast the machine is.

mod common;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ax25::{Frame, FrameKind, MAX_INFO, Params};
use common::{Station, settings};
use paxcore::PortId;
use paxcore::RadioId;
use paxcore::journal::{Journal, JournalFolder};
use paxcore::testing::{CH1, CON1, TestNet, ch};
use paxcore::{
    Command, ConnStatus, ConnectError, DeviceStatus, DisconnectReason, Event, IncomingConnect,
    JournalLine, LineMark, LoopbackPort, NoExtensions, OutputKind, Port, PortError, PortInfo,
    PortSink, RequestId, Settings,
};

fn params() -> Params {
    Params { irtt: 100, t2: 10, t3: 0, n2: 3, max_frame: 7, ..Params::default() }
}

/// A station with `port` as its port 0.
fn station(net: &TestNet, s: Settings, port: impl Port + 'static) -> Station {
    station_ext(net, s, port, Arc::new(NoExtensions))
}

fn station_ext(
    net: &TestNet,
    s: Settings,
    port: impl Port + 'static,
    ext: Arc<dyn paxcore::Extensions>,
) -> Station {
    let st = Station::new(net, s, ext);
    add_port(&st, port);
    st
}

fn add_port(st: &Station, port: impl Port + 'static) {
    st.cmd(st.core.devices().add_port(PortId(0), Box::new(port), params(), Vec::new()));
}

fn pair(sa: Settings, sb: Settings) -> (Station, Station) {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    (station(&net, sa, pa), station(&net, sb, pb))
}

/// Connects channel 1 of `a` (DG1FAZ) with channel 1 of `b` (DB0TST).
fn connect_pair(a: &mut Station, b: &mut Station) {
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    b.connected(1);
}

/// The frames a tap has seen since the last call.
fn tapped(tap: &mpsc::Receiver<Vec<u8>>) -> Vec<Frame> {
    tap.try_iter().map(|f| Frame::decode(&f).expect("a frame")).collect()
}

/// Without an acknowledgement a whole window is on the way: the maxframe of the port, with
/// AX.25 2.2 that of modulo 128. A disconnect asked for meanwhile waits for all of the text.
#[test]
fn a_whole_window_is_sent() {
    for (version, window) in [(None, 7), (Some(ax25::Version::Connect), 32)] {
        let net = TestNet::new();
        let (tx, tap) = mpsc::channel();
        let (pa, pb, switch) = LoopbackPort::pair("A", "B");
        let params = Params { version, n2: 20, ..params() };
        let add = |st: &Station, port| {
            st.cmd(st.core.devices().add_port(PortId(0), port, params, Vec::new()));
        };
        let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
        let mut b = Station::new(&net, settings("DB0TST", &[0]), Arc::new(NoExtensions));
        add(&a, Box::new(pa.with_tap(tx)));
        add(&b, Box::new(pb));
        connect_pair(&mut a, &mut b);
        a.advance(Duration::from_secs(1));
        tap.try_iter().for_each(drop);

        switch.set_down(true);
        let text = "0123456789abcde\n".repeat(16 * 100);
        a.cmd(Command::SendTextBlock { channel: ch(1), text: text.clone() });
        a.advance(Duration::from_millis(50));
        // (an I frame has an even control byte, with modulo 128 as well)
        let sent = tap.try_iter().filter(|f| f[14] & 1 == 0).count();
        assert_eq!(sent, window, "{version:?}");

        a.cmd(Command::Disconnect { channel: ch(1) });
        switch.set_down(false);
        assert_eq!(b.disconnected(1), DisconnectReason::Normal);
        assert_eq!(b.text(1, OutputKind::Received), text, "{version:?}");
    }
}

/// The core has slept until the disconnect: that time does not count for the T1 of the DISC,
/// which goes out once.
#[test]
fn a_disconnect_begins_its_time_at_the_disconnect() {
    let net = TestNet::new();
    let (tx, tap) = mpsc::channel();
    let (pa, pb, switch) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa.with_tap(tx));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    a.advance(Duration::from_millis(10_900));
    tap.try_iter().for_each(drop);
    switch.set_down(true);
    // (the second one ends the link at once)
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.advance(Duration::from_millis(50));
    let sent = || tap.try_iter().filter(|f| f[14] & 0xEF == 0x43).count();
    assert_eq!(sent(), 1, "one DISC");
}

/// The filter of the monitor: callsigns and the radio channel, both at once; a channel that no
/// port has hides nothing.
#[test]
fn the_monitor_filters() {
    let sb = settings("DB0TST", &[0]);
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), sb.clone());
    let id = match b.wait("port", |e| matches!(e, Event::PortStatus { info: Some(_), .. })) {
        Event::PortStatus { info: Some(info), .. } => info.id,
        _ => unreachable!(),
    };
    let ui = |a: &mut Station, dest: &str| {
        let mut s = settings("DG1FAZ", &[1]);
        s.ui_port = Some(PortId(0));
        (s.ui_destination, s.ui_my_call) = (dest.into(), "DG1FAZ".into());
        a.cmd(Command::Settings { settings: s });
        a.cmd(Command::SendText { channel: ch(0), text: format!("an {dest}\n") });
    };
    let filter = |b: &mut Station, calls: &str, radio: &str| {
        let mut s = sb.clone();
        (s.monitor_calls, s.monitor_radio) = (calls.into(), radio.into());
        b.cmd(Command::Settings { settings: s });
    };
    // (the frame shown after it tells that the other one has not been)
    filter(&mut b, "DB0*", &id);
    ui(&mut a, "CQ");
    ui(&mut a, "XX1XX DB0XYZ");
    b.wait_text(0, OutputKind::MonitorText, "an XX1XX DB0XYZ\n");
    assert!(!b.text(0, OutputKind::MonitorText).contains("an CQ"));
    filter(&mut b, "", "gone");
    ui(&mut a, "CQ");
    b.wait_text(0, OutputKind::MonitorText, "an CQ\n");
}

/// The core tells of the operator's input (`//activity`): of what they send, not of what a
/// window asks for on its own.
#[test]
fn input_of_the_operator() {
    #[derive(Default)]
    struct Count(std::sync::atomic::AtomicUsize);
    impl paxcore::Extensions for Count {
        fn operator_input(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let ext = Arc::new(Count::default());
    let mut a = Station::new(&TestNet::default(), settings("DG1FAZ", &[1]), ext.clone());
    let inputs = |a: &mut Station, c| {
        a.cmd(c);
        a.pump();
        ext.0.load(std::sync::atomic::Ordering::Relaxed)
    };
    assert_eq!(inputs(&mut a, Command::Snapshot { request: RequestId(1) }), 0);
    assert_eq!(inputs(&mut a, Command::Heard { request: RequestId(2), revision: 0 }), 0);
    let text = Command::SendText { channel: paxcore::Console::Monitor, text: "CQ\n".into() };
    assert_eq!(inputs(&mut a, text), 1);
    assert_eq!(inputs(&mut a, Command::Disconnect { channel: ch(1) }), 2);
}

/// A beacon goes out at once and every so many minutes until it is ended; once: only once. A
/// client that comes later finds it in the snapshot, a new core has none.
#[test]
fn the_beacon_repeats() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), settings("DB0TST", &[0]));
    let radio = match a.wait("port", |e| matches!(e, Event::PortStatus { info: Some(_), .. })) {
        Event::PortStatus { info: Some(info), .. } => info.id,
        _ => unreachable!(),
    };
    let beacon = |minutes| paxcore::Beacon {
        radio: radio.clone(),
        my_call: "DG1FAZ-1".into(),
        destination: "BEACON DB0ABC".into(),
        text: "Grüße\nJN49\n".into(),
        minutes,
    };
    let start = |a: &mut Station, b| a.cmd(Command::Beacon { beacon: Some(b) });
    let heard = |b: &mut Station| {
        b.pump();
        b.text(0, OutputKind::MonitorText).matches("Grüße\nJN49\n").count()
    };
    let told = |a: &mut Station| match a.wait("beacon", |e| matches!(e, Event::Beacon { .. })) {
        Event::Beacon { state } => state,
        _ => unreachable!(),
    };
    let minutes = |n: u64| std::time::Duration::from_secs(60 * n);

    start(&mut a, beacon(0));
    b.wait_text(0, OutputKind::MonitorRx, "DG1FAZ-1 > BEACON v DB0ABC UI^]\n");
    a.advance(minutes(60));
    assert_eq!(heard(&mut b), 1);
    assert!(!a.log.iter().any(|e| matches!(e, Event::Beacon { .. })));

    start(&mut a, beacon(10));
    let s = told(&mut a).unwrap();
    assert_eq!((s.beacon, s.next, s.sent, s.waiting), (beacon(10), 600, 1, false));
    a.advance(minutes(9));
    assert_eq!(heard(&mut b), 2);
    a.cmd(Command::Snapshot { request: paxcore::RequestId::default() });
    match a.wait("snapshot", |e| matches!(e, Event::Snapshot { .. })) {
        Event::Snapshot { snapshot, .. } => assert_eq!(snapshot.beacon.unwrap().next, 60),
        _ => unreachable!(),
    }
    a.advance(minutes(22));
    assert_eq!(heard(&mut b), 5);
    assert_eq!((told(&mut a).unwrap().sent, told(&mut a).unwrap().sent), (2, 3));

    a.cmd(Command::Beacon { beacon: None });
    a.wait("the end", |e| matches!(e, Event::Beacon { state: None }));
    a.advance(minutes(60));
    assert_eq!(heard(&mut b), 5);

    // every minute
    start(&mut a, beacon(1));
    a.advance(minutes(3));
    assert_eq!(heard(&mut b), 9);
    // (more seldom than once a day it does not go)
    start(&mut a, beacon(2000));
    a.wait(
        "once a day",
        |e| matches!(e, Event::Beacon { state: Some(s) } if s.beacon.minutes == 1440),
    );
    a.cmd(Command::Beacon { beacon: None });
    a.wait("the end", |e| matches!(e, Event::Beacon { state: None }));

    // without its radio channel: once, a message; else it waits for it, told once
    start(&mut a, paxcore::Beacon { radio: "gone".into(), ..beacon(0) });
    a.wait("message", |e| matches!(e, Event::Message { .. }));
    start(&mut a, paxcore::Beacon { radio: "gone".into(), ..beacon(30) });
    let n = a.log.len();
    a.advance(minutes(3));
    let mut states = std::iter::repeat_with(|| told(&mut a)).flatten();
    assert_eq!(states.find(|s| s.waiting).unwrap().sent, 0);
    let more = a.log[n..].iter().filter(|e| matches!(e, Event::Beacon { .. }));
    assert_eq!(more.count(), 1);
    // and a wrong call is refused; the one running stays
    start(&mut a, paxcore::Beacon { my_call: "1".repeat(9), ..beacon(30) });
    a.wait("message", |e| matches!(e, Event::Message { .. }));
    a.pump();
    assert!(!matches!(a.log.last(), Some(Event::Beacon { state: None })));
}

/// The frames of a recording: all that the port has received and sent, whatever the monitor
/// shows, from the first question on.
#[test]
fn frames_for_a_recording() {
    let mut sb = settings("DB0TST", &[0]);
    sb.monitor = 0;
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), sb);
    let ask = |s: &mut Station, after: Option<u32>| {
        s.cmd(Command::Frames { request: paxcore::RequestId::default(), after });
        match s.wait("frames", |e| matches!(e, Event::Frames { .. })) {
            Event::Frames { last, frames, .. } => (last, frames),
            _ => unreachable!(),
        }
    };
    assert_eq!(ask(&mut b, None), (0, vec![]));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    let (last, frames) = ask(&mut b, Some(0));
    assert_eq!(last as usize, frames.len());
    let seen = |sent, kind| {
        frames.iter().any(|f| {
            f.sent == sent && f.port == PortId(0) && Frame::decode(&f.data).unwrap().kind() == kind
        })
    };
    assert!(seen(true, ax25::FrameKind::UA), "{frames:?}");
    assert!(seen(false, ax25::FrameKind::SABM) || seen(false, ax25::FrameKind::SABME));
}

/// The stations heard are listed whatever the monitor shows, the own ones are not; without a
/// change the answer says so.
#[test]
fn stations_heard() {
    let mut sb = settings("DB0TST", &[0]);
    sb.monitor = 0;
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), sb);
    let heard = |s: &mut Station, revision: u32| {
        s.cmd(Command::Heard { request: paxcore::RequestId::default(), revision });
        match s.wait("heard", |e| matches!(e, Event::Heard { .. })) {
            Event::Heard { revision, stations, .. } => (revision, stations),
            _ => unreachable!(),
        }
    };
    assert_eq!(heard(&mut b, 0).1, Some(vec![]));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    let (revision, stations) = heard(&mut b, 0);
    let stations = stations.unwrap();
    assert_eq!(stations.len(), 1);
    assert_eq!((stations[0].call.as_str(), stations[0].port), ("DG1FAZ-1", PortId(0)));
    assert!(stations[0].frames > 0 && stations[0].via.is_empty());
    assert!(b.text(0, OutputKind::MonitorRx).is_empty());
    let (again, stations) = heard(&mut b, revision);
    assert_eq!((again == revision, stations.is_none()), (true, true));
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

    // the figures of the link inspector: A has sent at least the long text, B received it
    let stats = |s: &mut Station| {
        s.cmd(Command::LinkStats { request: paxcore::RequestId::default(), channel: ch(1) });
        match s.wait("link stats", |e| matches!(e, Event::LinkStats { channel: CH1, .. })) {
            Event::LinkStats { stats, .. } => stats.expect("a connection"),
            _ => unreachable!(),
        }
    };
    let (sa, sb) = (stats(&mut a), stats(&mut b));
    assert!(sa.tx_bytes >= long.len() as u64 && sb.rx_bytes >= long.len() as u64);
    let (la, lb) = (sa.l2.expect("own layer 2"), sb.l2.expect("own layer 2"));
    assert!(la.i_sent >= 8 && la.i_resent == 0 && lb.i_received >= 8, "{la:?} {lb:?}");
    a.cmd(Command::LinkStats { request: paxcore::RequestId::default(), channel: ch(5) });
    a.wait(
        "no link",
        |e| matches!(e, Event::LinkStats { channel, stats: None, .. } if *channel == 5),
    );

    a.cmd(Command::Disconnect { channel: ch(1) });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-1: Getrennt von DB0TST\n\n"));
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Getrennt von DG1FAZ-1\n\n"));
}

/// A device the factory cannot build (none of that kind here): the port shows an error, and
/// a connect through it is refused instead of waiting for it.
#[test]
fn a_device_that_cannot_be_built_is_an_error() {
    let net = TestNet::new();
    let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    a.cmd(Command::AddPort {
        port: PortId(0),
        device: paxcore::DeviceKind::Flexnet(Default::default()),
        saved: Vec::new(),
    });
    a.wait("error", |e| {
        matches!(e, Event::PortStatus { port: PortId(0), status: DeviceStatus::Error, .. })
    });
    assert!(a.connect("DG1FAZ", "DB0TST").is_err());
}

#[test]
fn refused_connect() {
    let mut sb = settings("DB0TST", &[0]);
    sb.incoming = IncomingConnect::Busy;
    let (mut a, _b) = pair(settings("DG1FAZ", &[0]), sb);
    let no = a.connect("DG1FAZ", "DB0TST").unwrap();
    assert_eq!(a.disconnected(no), DisconnectReason::Busy);
    assert!(a.text(no, OutputKind::Status).contains("DG1FAZ: Besetzt. Getrennt von DB0TST"));
    assert!(a.log.iter().all(|e| !matches!(e, Event::Connected { .. })));
}

#[test]
fn link_failure() {
    let net = TestNet::new();
    let (pa, pb, switch) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    switch.set_down(true);
    a.cmd(Command::SendText { channel: ch(1), text: "ins Leere\n".into() });
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    assert!(a.text(1, OutputKind::Status).contains("Verbindungsfehler. Getrennt von DB0TST"));
    // the status bar saw the link polling
    assert!(
        a.log.iter().any(|e| matches!(e, Event::LinkStatus { status, .. } if status.tries > 0))
    );

    // nobody answers at all
    switch.set_down(false);
    let no = a.connect("DG1FAZ", "DB0XXX").unwrap();
    assert_eq!(a.disconnected(no), DisconnectReason::LinkFailure);
}

#[test]
fn monitor() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[0]), settings("DB0TST", &[0]));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: ch(1), text: "Monitor-Test\n".into() });
    b.wait_text(1, OutputKind::Received, "Monitor-Test\n");
    a.wait_text(0, OutputKind::MonitorTx, "[000: DG1FAZ > DB0TST SABM+]\n");
    a.wait_text(0, OutputKind::MonitorRx, "[000: DB0TST > DG1FAZ UA-]\n");
    b.wait_text(0, OutputKind::MonitorRx, "[000: DG1FAZ > DB0TST SABM+]\n");
    b.wait_text(0, OutputKind::MonitorText, "Monitor-Test\n");

    // without a destination: a message box, no frame
    a.cmd(Command::SendText { channel: ch(0), text: "ohne Ziel\n".into() });
    match a.wait("message", |e| matches!(e, Event::Message { text: _ })) {
        Event::Message { text: m } => assert!(m.contains("UI"), "{m}"),
        _ => unreachable!(),
    }

    // to a radio channel that is not there: the message names it
    let mut s = settings("DG1FAZ", &[0]);
    (s.ui_destination, s.ui_my_call) = ("CQ".into(), "DG1FAZ".into());
    for (radio, says) in [("PR430:COM9", "verfügbar: PR430:COM9"), ("", "Kein Kanal")] {
        s.ui_radio = radio.into();
        a.cmd(Command::Settings { settings: s.clone() });
        a.cmd(Command::SendText { channel: ch(0), text: "ohne Kanal\n".into() });
        match a.wait("message", |e| matches!(e, Event::Message { .. })) {
            Event::Message { text: m } => assert!(m.contains(says), "{m}"),
            _ => unreachable!(),
        }
    }

    // UI frames from the monitor channel
    let mut s = settings("DG1FAZ", &[0]);
    s.ui_port = Some(PortId(0));
    s.ui_destination = "CQ".into();
    s.ui_my_call = "DG1FAZ".into();
    a.cmd(Command::Settings { settings: s });
    a.cmd(Command::SendText { channel: ch(0), text: "Hallo alle\n".into() });
    b.wait_text(0, OutputKind::MonitorRx, "[000: DG1FAZ > CQ UI^]\n");
    b.wait_text(0, OutputKind::MonitorText, "Hallo alle\n");

    // the device of port 0 now second in the list: device number 1
    b.cmd(Command::DeviceNumbers { numbers: vec![None, Some(PortId(0))] });
    a.cmd(Command::SendText { channel: ch(0), text: "Nummer\n".into() });
    b.wait_text(0, OutputKind::MonitorRx, "[100: DG1FAZ > CQ UI^]\n");
}

#[test]
fn several_channels() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1, 2]), settings("DB0TST", &[0]));
    // without SSID: the SSIDs of the own call one after the other
    // one link after the other, so that B numbers its channels in the same order as A
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    b.connected(1);
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(2));
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::NoSsid));
    a.connected(2);
    b.connected(2);
    a.cmd(Command::SendText { channel: ch(2), text: "auf Kanal 2\n".into() });
    a.cmd(Command::SendText { channel: ch(1), text: "auf Kanal 1\n".into() });
    b.wait_text(2, OutputKind::Received, "auf Kanal 2\n");
    b.wait_text(1, OutputKind::Received, "auf Kanal 1\n");
    assert!(!b.text(1, OutputKind::Received).contains("Kanal 2"));
    b.cmd(Command::SendText { channel: ch(2), text: "zurück\n".into() });
    a.wait_text(2, OutputKind::Received, "zurück\n");

    // B disconnects channel 1 at once (second level)
    b.cmd(Command::Disconnect { channel: ch(1) });
    b.cmd(Command::Disconnect { channel: ch(1) });
    // the second level: the sound of the disconnect again
    b.wait("disconnect again", |e| matches!(e, Event::DisconnectAgain { channel: CH1 }));
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    // channel 1 is free again
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
}

#[test]
fn reserved_channel_is_left_for_the_connect_dialog() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1, 2]), settings("DB0TST", &[0]));
    // the connect dialog of B is open on channel 1: the incoming connect takes channel 2
    b.cmd(Command::Reserve { channel: ch(1), reserved: true });
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    b.connected(2);
    // the dialog closed: channel 1 is free for the next one
    b.cmd(Command::Reserve { channel: ch(1), reserved: false });
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(2));
    a.connected(2);
    b.connected(1);
}

#[test]
fn all_channels_busy() {
    let mut sb = settings("DB0TST", &[0]);
    sb.channels = 1;
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1, 2]), sb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    b.connected(1);
    a.connected(1);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(2);
    a.wait_text(2, OutputKind::Received, "<Paxon>: Alle Kanäle sind belegt.\n");
    assert_eq!(a.disconnected(2), DisconnectReason::Normal);
}

#[test]
fn links_kept_across_restart() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: ch(1), text: "vorher\n".into() });
    b.wait_text(1, OutputKind::Received, "vorher\n");

    let events = a.shutdown(true);
    assert!(matches!(events.last(), Some(Event::Stopped { .. })));
    let saved = Station::saved(&events);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].path, "DB0TST");
    assert!(events.iter().all(|e| !matches!(e, Event::Disconnected { .. })));

    let mut a2 = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    a2.cmd(a2.core.devices().add_port(PortId(0), Box::new(pa2), params(), saved));
    a2.wait("restored", |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected && i.call == "DB0TST"));
    a2.cmd(Command::SendText { channel: ch(1), text: "nachher\n".into() });
    b.wait_text(1, OutputKind::Received, "nachher\n");
    b.cmd(Command::SendText { channel: ch(1), text: "auch hier\n".into() });
    a2.wait_text(1, OutputKind::Received, "auch hier\n");
    assert!(b.log.iter().all(|e| !matches!(e, Event::Disconnected { .. })));
}

/// The character set of a connection comes back with it: the one chosen, and for "Automatic"
/// that the other station writes UTF-8.
#[test]
fn a_kept_link_keeps_its_character_set() {
    use paxcore::Charset;
    for charset in [Charset::Utf8, Charset::Auto] {
        let net = TestNet::new();
        let (pa, pb, _) = LoopbackPort::pair("A", "B");
        let pa2 = pa.clone();
        let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
        let mut b = station(&net, settings("DB0TST", &[0]), pb);
        a.connect("DG1FAZ", "DB0TST").unwrap();
        a.connected(1);
        b.connected(1);
        a.cmd(Command::SetCharset { channel: ch(1), charset });
        b.cmd(Command::SendBytes { channel: ch(1), data: "Grüße\r".as_bytes().to_vec() });
        a.wait_text(1, OutputKind::Received, "Grüße\n");
        let saved = Station::saved(&a.shutdown(true));

        let mut a2 = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
        a2.cmd(a2.core.devices().add_port(PortId(0), Box::new(pa2), params(), saved));
        a2.wait("restored", |e| {
            matches!(e, Event::Channel { info: i }
                if i.status == ConnStatus::Connected && i.charset == charset)
        });
        a2.cmd(Command::SendText { channel: ch(1), text: "Привет\n".into() });
        b.wait_text(1, OutputKind::Received, "Привет\n");
    }
}

/// The last line of the console may still be open at the start (the prompt of a node): a
/// status line begins below it.
#[test]
fn a_status_line_starts_below_an_open_line_of_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let folder = JournalFolder { dir: dir.path().join("Text Buffers"), legacy: None };
    let mut j = Journal::open(1, 100, &folder, true);
    j.write(OutputKind::Received, "=>", 1);
    j.save();
    drop(j);
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let _b = station(&net, settings("DB0TST", &[0]), pb);
    a.core.open_journals(folder);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    let status = a.text(1, OutputKind::Status);
    assert!(status.starts_with("\nDG1FAZ:"), "{status:?}");
}

#[test]
fn kept_link_without_a_channel_is_disconnected() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    let mut saved = Station::saved(&a.shutdown(true));
    assert_eq!(saved.len(), 1);

    // the program comes back with one channel, taken by the connect dialog; the link had
    // another one
    saved[0].channel = Some(ch(2));
    let mut sa = settings("DG1FAZ", &[0]);
    sa.channels = 1;
    let mut a2 = Station::new(&net, sa, Arc::new(NoExtensions));
    a2.cmd(Command::Reserve { channel: ch(1), reserved: true });
    a2.cmd(a2.core.devices().add_port(PortId(0), Box::new(pa2), params(), saved));
    // B does not keep the link until its link failure
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    // and the user is told why the connection is gone
    a2.wait("message", |e| {
        matches!(e, Event::Message { text: m }
            if m == "Die Verbindung mit DB0TST wurde getrennt, weil kein Kanal für sie frei ist.")
    });
    assert!(
        a2.log
            .iter()
            .all(|e| !matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected))
    );
}

/// A transfer that takes "#BIN#<n>" and then n bytes; remote command "//echo" answers.
struct TestExt;

struct Bin {
    want: usize,
    got: Vec<u8>,
}

impl paxcore::Protocol for Bin {
    fn name(&self) -> &str {
        "test-bin"
    }

    fn receive(&mut self, data: &[u8], io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        let mut d = data;
        if self.want == 0 {
            // the start line comes first
            let end = d.iter().position(|&b| b == b'\r').unwrap() + 1;
            self.want = std::str::from_utf8(&d[5..end - 1]).unwrap().parse().unwrap();
            d = &d[end..];
        }
        self.got.extend_from_slice(d);
        if self.got.len() >= self.want {
            // what follows the file is text again
            let rest = self.got.split_off(self.want);
            io.pass_back(&rest);
            io.display(&format!("{} Bytes empfangen\n", self.got.len()), OutputKind::Info);
            io.send(b"#OK#\r");
            paxcore::Flow::Done
        } else {
            paxcore::Flow::Continue
        }
    }
}

/// A file to send: its header line goes out first (shown always),
/// then it waits for "ok" from the other station; whatever else comes is its data.
struct Sender {
    name: String,
    sent: bool,
}

impl paxcore::Protocol for Sender {
    fn name(&self) -> &str {
        "test-send"
    }

    fn poll(&mut self, io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        if !self.sent {
            self.sent = true;
            io.send(format!("#FILE {}\r", self.name).as_bytes());
            io.display(&format!("#FILE {}\n", self.name), OutputKind::Sent);
        }
        paxcore::Flow::Continue
    }

    fn receive(&mut self, data: &[u8], _io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        if data.windows(3).any(|w| w == b"ok\r") {
            paxcore::Flow::Done
        } else {
            paxcore::Flow::Continue
        }
    }

    fn send_name(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

struct Remote;

impl paxcore::RemoteCommands for Remote {
    fn command(&mut self, line: &[u8], io: &mut paxcore::ProtocolIo) {
        if line.starts_with(b"//echo ") {
            let mut r = line[7..].to_vec();
            r.splice(0..0, b"<Paxon>: ".iter().copied());
            io.send(&r);
        } else if let Some(t) = line.strip_prefix(b"//show ") {
            // an answer, echoed as sent text
            io.send(t);
            io.echo(&String::from_utf8_lossy(t).replace('\r', "\n"));
        } else if let Some(t) = line.strip_prefix(b"//read ") {
            // two files into the send queue, behind those queued already
            let n = io.queued_files();
            for k in 0..2 {
                let name = format!("{}-{n}-{k}", String::from_utf8_lossy(t).trim_end());
                io.start_protocol(Box::new(Sender { name, sent: false }));
            }
        } else if line.starts_with(b"//panic") {
            panic!("test: remote command fails");
        }
    }
}

/// A transfer with a program error at its first data.
struct Failing;

impl paxcore::Protocol for Failing {
    fn name(&self) -> &str {
        "test-failing"
    }

    fn receive(&mut self, data: &[u8], _io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        if data.starts_with(b"#BIN#FAIL") {
            return paxcore::Flow::Continue;
        }
        panic!("test: transfer fails");
    }
}

/// Answers how YAPP starts, and is done.
struct Yapp;

impl paxcore::Protocol for Yapp {
    fn name(&self) -> &str {
        "test-yapp"
    }

    fn receive(&mut self, data: &[u8], io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        assert_eq!(data, b"\x05\x01");
        io.send(b"yapp\r");
        paxcore::Flow::Done
    }
}

impl paxcore::Extensions for TestExt {
    fn start_protocol(
        &self,
        line: &[u8],
        _: &paxcore::ConnectionInfo,
    ) -> Option<Box<dyn paxcore::Protocol>> {
        if line.starts_with(b"#BIN#FAIL") {
            return Some(Box::new(Failing));
        }
        if line == b"\x05\x01" {
            return Some(Box::new(Yapp));
        }
        line.starts_with(b"#BIN#")
            .then(|| Box::new(Bin { want: 0, got: Vec::new() }) as Box<dyn paxcore::Protocol>)
    }

    fn remote_commands(
        &self,
        _: &paxcore::ConnectionInfo,
    ) -> Option<Box<dyn paxcore::RemoteCommands>> {
        Some(Box::new(Remote))
    }
}

#[test]
fn program_errors_end_only_the_transfer_or_command() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: ch(1), text: "//panic\n".into() });
    a.cmd(Command::SendText { channel: ch(1), text: "//echo eins\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: eins\n");
    a.cmd(Command::SendText { channel: ch(1), text: "#BIN#FAIL\n".into() });
    b.wait("transfer runs", |e| matches!(e, Event::CanCancel { channel: CH1, can: true }));
    a.cmd(Command::SendText { channel: ch(1), text: "daten\n".into() });
    b.wait("transfer ended", |e| matches!(e, Event::CanCancel { channel: CH1, can: false }));
    a.cmd(Command::SendText { channel: ch(1), text: "//echo zwei\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: zwei\n");
}

#[test]
fn hooks() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    // a line of the user is no remote command; the line of a terminal is
    a.cmd(Command::SendText { channel: ch(1), text: "//echo hallo\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: hallo\n");

    // the file and, in the same frame, text after it: a remote command
    let mut data = vec![0xA5u8; 600];
    data.extend_from_slice(b"danach\r//echo nachher\r");
    a.cmd(Command::SendText { channel: ch(1), text: "#BIN#600\n".into() });
    a.cmd(Command::SendBytes { channel: ch(1), data });
    b.wait_text(1, OutputKind::Info, "600 Bytes empfangen\n");
    b.wait("transfer end", |e| matches!(e, Event::Transfer { progress: None, .. }));
    a.wait_text(1, OutputKind::Received, "#OK#\n");
    b.wait_text(1, OutputKind::Received, "danach\n//echo nachher\n");
    a.wait_text(1, OutputKind::Received, "<Paxon>: nachher\n");
    // back to text
    a.cmd(Command::SendText { channel: ch(1), text: "wieder Text\n".into() });
    b.wait_text(1, OutputKind::Received, "wieder Text\n");

    // the answer of a remote command shows only with LocalEcho
    a.cmd(Command::SendText { channel: ch(1), text: "//show eins\n".into() });
    b.wait_text(1, OutputKind::Sent, "eins\n");
    b.cmd(Command::SetLocalEcho { channel: ch(1), on: false });
    a.cmd(Command::SendText { channel: ch(1), text: "//show zwei\n".into() });
    a.wait_text(1, OutputKind::Received, "zwei\n");
    b.cmd(Command::SetLocalEcho { channel: ch(1), on: true });
    a.cmd(Command::SendText { channel: ch(1), text: "//show drei\n".into() });
    b.wait_text(1, OutputKind::Sent, "drei\n");
    assert!(!b.text(1, OutputKind::Sent).contains("zwei"));
}

/// YAPP starts with a packet of its own, not with a line; within a text it is none.
#[test]
fn yapp_starts_with_a_packet() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    let send = |a: &mut Station, data: &[u8]| {
        a.cmd(Command::SendBytes { channel: ch(1), data: data.to_vec() });
    };
    send(&mut a, b"a\x05\x01");
    a.cmd(Command::SendText { channel: ch(1), text: "\n//echo eins\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: eins\n");
    assert!(!a.text(1, OutputKind::Received).contains("yapp"));
    for (n, start) in [&b"\x05\x01"[..], b"\n\x05\x01", b"\r\x05\x01"].into_iter().enumerate() {
        send(&mut a, start);
        a.wait_text(1, OutputKind::Received, &"yapp\n".repeat(n + 1));
    }
    b.wait("the end", |e| matches!(e, Event::CanCancel { channel: CH1, can: false }));
}

/// Files of a remote command go through the send queue one after the other; a header line
/// received while one is sent belongs to it and starts nothing; the header a protocol shows
/// is shown without LocalEcho too.
#[test]
fn send_queue() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    b.cmd(Command::SetLocalEcho { channel: ch(1), on: false });
    a.cmd(Command::SendText { channel: ch(1), text: "//read f\n".into() });
    let queue = |files: &[&str]| {
        let files: Vec<String> = files.iter().map(|s| s.to_string()).collect();
        move |e: &Event| matches!(e, Event::SendQueue { channel: CH1, files: f, .. } if *f == files)
    };
    b.wait("both queued", queue(&["f-0-0", "f-0-1"]));
    a.wait_text(1, OutputKind::Received, "#FILE f-0-0\n");
    b.wait_text(1, OutputKind::Sent, "#FILE f-0-0\n");
    // a header line during the send is data of the send
    a.cmd(Command::SendText { channel: ch(1), text: "#BIN#5\nok\n".into() });
    b.wait("first done", queue(&["f-0-1"]));
    a.wait_text(1, OutputKind::Received, "#FILE f-0-1\n");
    a.cmd(Command::SendText { channel: ch(1), text: "ok\n".into() });
    b.wait("all done", queue(&[]));
    assert!(!b.text(1, OutputKind::Info).contains("Bytes empfangen"));
}

/// Watches the received lines: "pruefe" starts work done elsewhere (a thread of the program);
/// its result appears in `result` when the test says the work is done.
struct WatchExt {
    result: Arc<Mutex<Option<String>>>,
}

struct Watcher {
    result: Arc<Mutex<Option<String>>>,
    working: bool,
}

impl paxcore::LineWatcher for Watcher {
    fn line(&mut self, line: &[u8], _io: &mut paxcore::ProtocolIo) {
        if line == b"pruefe\r" {
            self.working = true;
        }
    }

    fn busy(&self) -> bool {
        self.working
    }

    fn poll(&mut self, io: &mut paxcore::ProtocolIo) {
        if let Some(t) = self.result.lock().unwrap().take() {
            self.working = false;
            io.prompt(&t);
        }
    }
}

impl paxcore::Extensions for WatchExt {
    fn line_watcher(&self, _: &paxcore::ConnectionInfo) -> Option<Box<dyn paxcore::LineWatcher>> {
        Some(Box::new(Watcher { result: self.result.clone(), working: false }))
    }
}

#[test]
fn line_watcher_reports_later() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let result = Arc::new(Mutex::new(None));
    let ext = Arc::new(WatchExt { result: result.clone() });
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, ext);
    connect_pair(&mut a, &mut b);
    a.cmd(Command::SendText { channel: ch(1), text: "pruefe\n".into() });
    b.wait_text(1, OutputKind::Received, "pruefe\n");
    // the work takes its time: nothing is reported meanwhile
    b.advance(Duration::from_secs(3));
    assert_eq!(b.text(1, OutputKind::Info), "");
    // no traffic any more: the core asks the watcher on its own, ten times a second
    *result.lock().unwrap() = Some("geprueft".to_string());
    let before = net.elapsed();
    b.wait_text(1, OutputKind::Info, "<Paxon>: geprueft\n");
    assert!(net.elapsed() - before <= Duration::from_millis(100), "{:?}", net.elapsed() - before);
}

/// Answers a DieBox login line with "PRIV" and the time.
struct DieboxExt;

impl paxcore::Extensions for DieboxExt {
    fn diebox_login(&self, line: &[u8], _: &paxcore::ConnectionInfo) -> paxcore::DieboxLogin {
        let l = String::from_utf8_lossy(line);
        match l.find("Login: ") {
            Some(i) => paxcore::DieboxLogin {
                responses: vec![format!("PRIV {}", l[i + 7..].trim_end())],
                done: true,
                ..Default::default()
            },
            None => paxcore::DieboxLogin::default(),
        }
    }
}

#[test]
fn diebox_login_and_greeting_with_control_characters() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, Arc::new(DieboxExt));
    let sb = Settings { greeting: "Hallo^^DG1FAZ^M".into(), ..settings("DB0BOX", &[0]) };
    let mut b = station(&net, sb, pb);
    a.connect("DG1FAZ", "DB0BOX").unwrap();
    a.connected(1);
    b.connected(1);
    // "^^" is a caret, "^M" a CR
    a.wait_text(1, OutputKind::Received, "Hallo^DG1FAZ\n");
    b.cmd(Command::SendText { channel: ch(1), text: "DieBox 1.9\nLogin: 24.12.26 18:30\n".into() });
    b.wait_text(1, OutputKind::Received, "PRIV 24.12.26 18:30\n");
    // the login is over: later login lines are not answered
    b.cmd(Command::SendText { channel: ch(1), text: "Login: 24.12.26 18:31\nEnde\n".into() });
    b.wait_text(1, OutputKind::Received, "PRIV 24.12.26 18:30\n");
    a.wait_text(1, OutputKind::Received, "Ende\n");
    a.cmd(Command::SendText { channel: ch(1), text: "fertig\n".into() });
    b.wait_text(1, OutputKind::Received, "fertig\n");
    assert!(
        !b.text(1, OutputKind::Received).contains("18:31\n"),
        "{}",
        b.text(1, OutputKind::Received)
    );
}

/// The greeting goes out as it is: no CR is added at its end (TTexts.SendTextItem).
#[test]
fn greeting_without_line_end_stays_open() {
    let sb = Settings { greeting: "Hallo, ".into(), ..settings("DB0TST", &[0]) };
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), sb);
    a.connect("DG1FAZ", "db0tst").unwrap();
    a.connected(1);
    b.connected(1);
    b.cmd(Command::SendText { channel: ch(1), text: "Ende\n".into() });
    a.wait_text(1, OutputKind::Received, "Hallo, Ende\n");
}

/// The status lines get their gutter image (5 connected, 6 disconnected) and, with Timestamp,
/// date and time at their end; the monitor headers the time of day.
#[test]
fn status_lines_with_image_and_timestamp() {
    // the timestamp follows the regional settings: fixed (German) ones here
    locale::set_current(Some(locale::Locale::fixed()));
    let mut sa = settings("DG1FAZ", &[1]);
    sa.timestamp = true;
    let (mut a, mut b) = pair(sa, settings("DB0TST", &[0]));
    a.connect("DG1FAZ", "db0tst").unwrap();
    a.connected(1);
    b.connected(1);
    a.advance(Duration::from_secs(90));
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.disconnected(1);
    b.disconnected(1);
    // each image right before its status text
    let seq: Vec<String> = a
        .log
        .iter()
        .filter_map(|e| match e {
            Event::LineMark { channel: CON1, mark } => Some(format!("[{mark:?}]")),
            Event::Output { channel: CON1, kind: OutputKind::Status, text } if text != "\n" => {
                Some(text.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(seq.len(), 4, "{seq:?}");
    assert_eq!(seq[0], "[Connected]");
    assert_eq!(seq[2], "[Disconnected]");
    // the clock of the net starts at TestNet::START; the disconnect comes 90 s later
    assert_eq!(seq[1], "DG1FAZ-1: Verbunden mit DB0TST (08.12.2026 14:05:33)\n");
    assert_eq!(seq[3], "DG1FAZ-1: Getrennt von DB0TST (08.12.2026 14:07:03)\n\n");
    // the monitor headers begin with the time of day
    let mon = a.text(0, OutputKind::MonitorTx);
    assert!(mon.starts_with("[14:05:33."), "{mon}");
    // without Timestamp neither
    assert!(!b.text(0, OutputKind::MonitorRx).contains(":05:"));
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Getrennt von DG1FAZ-1\n\n"));
}

/// The journal of a channel's console keeps what the core wrote there, as lines with their
/// marks and times; a client asks for it page by page.
#[test]
fn the_journal_keeps_the_lines_of_a_console() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), settings("DB0TST", &[0]));
    connect_pair(&mut a, &mut b);
    b.cmd(Command::SendText { channel: ch(1), text: "Hallo\nDu".into() });
    a.wait_text(1, OutputKind::Received, "Hallo\nDu");
    let page = |a: &mut Station, before, count| {
        let request = RequestId(7);
        a.cmd(Command::JournalPage { request, channel: ch(1), before, count });
        a.net().settle();
        a.pump();
        a.log
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::JournalPage { request: RequestId(7), channel: CON1, lines } => {
                    Some(lines.clone())
                }
                _ => None,
            })
            .expect("an answer")
    };
    let text = |l: &JournalLine| l.runs.iter().map(|r| r.text.as_str()).collect::<String>();
    let lines = page(&mut a, None, 100);
    let texts: Vec<String> = lines.iter().map(text).collect();
    assert_eq!(texts.last().map(String::as_str), Some("Du"), "{texts:?}");
    assert_eq!(texts[texts.len() - 2], "Hallo");
    assert_eq!(lines.last().unwrap().end, None, "the cursor's line");
    // the status line starts with its mark
    let status = lines.iter().find(|l| text(l).contains("Verbunden mit DB0TST")).unwrap();
    assert_eq!(status.mark, Some(LineMark::Connected));
    assert_eq!(status.runs[0].kind, OutputKind::Status);
    // the time of the net's clock, in UTC
    let start = TestNet::START.to_zoned_datetime(jiff::tz::TimeZone::UTC).unwrap();
    assert_eq!(lines[0].runs[0].time, start.timestamp().as_second());
    // pages count back from a line
    let before = lines.last().unwrap().no;
    let older = page(&mut a, Some(before), 1);
    assert_eq!(older.iter().map(text).collect::<Vec<_>>(), ["Hallo"]);
    a.cmd(Command::ClearJournal { channel: ch(1) });
    assert!(page(&mut a, None, 100).is_empty());
}

/// The snapshot tells the state a client would have built from the events; a subscription
/// keeps the output of other consoles away, not out of their journals.
#[test]
fn snapshot_and_subscriptions() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), settings("DB0TST", &[0]));
    connect_pair(&mut a, &mut b);
    a.cmd(Command::Reserve { channel: ch(2), reserved: true });
    a.cmd(Command::Settings { settings: settings("DG1FAZ", &[1]) });
    let snapshot = |a: &mut Station| {
        a.cmd(Command::Snapshot { request: RequestId(9) });
        a.net().settle();
        a.pump();
        a.log
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::Snapshot { request: RequestId(9), snapshot } => Some(snapshot.clone()),
                _ => None,
            })
            .expect("an answer")
    };
    let s = snapshot(&mut a);
    assert_eq!(s.revision, 1);
    assert_eq!(s.channels.len(), s.settings.channels);
    let c = &s.channels[0];
    assert_eq!(c.info.status, ConnStatus::Connected);
    assert_eq!(c.info.call, "DB0TST");
    assert!(s.channels[1].reserved);
    assert_eq!(s.ports.len(), 1);
    assert_eq!(s.ports[0].status, DeviceStatus::Ready);
    // only channel 2 and no monitor: the text on channel 1 does not come
    a.cmd(Command::Subscribe { channels: Some(vec![ch(2)]), monitor: false });
    a.net().settle();
    a.pump();
    let from = a.log.len();
    b.cmd(Command::SendText { channel: ch(1), text: "geheim\n".into() });
    b.wait_text(1, OutputKind::Sent, "geheim");
    a.net().run_until(Duration::from_secs(10), || false);
    a.pump();
    let consoles = a.log[from..].iter().filter(|e| matches!(e, Event::Output { .. })).count();
    assert_eq!(consoles, 0, "{:?}", &a.log[from..]);
    // the journal has it all the same
    a.cmd(Command::JournalPage { request: RequestId(1), channel: ch(1), before: None, count: 5 });
    a.net().settle();
    a.pump();
    let has = a.log.iter().any(|e| match e {
        Event::JournalPage { channel: CON1, lines, .. } => {
            lines.iter().any(|l| l.runs.iter().any(|r| r.text.contains("geheim")))
        }
        _ => false,
    });
    assert!(has);
}

// ---------------------------------------------------------------------------------------------
// Ports that come and go

/// What the test sees and does of a [`WatchedPort`].
#[derive(Default)]
struct PortState {
    sink: Option<PortSink>,
    opened: usize,
    closed: usize,
    /// The next `service` fails with this text.
    service_error: Option<String>,
    /// What `set_dama` was told, in order.
    dama: Vec<bool>,
}

/// A loopback end the test can watch and let fail.
struct WatchedPort {
    inner: LoopbackPort,
    state: Arc<Mutex<PortState>>,
    /// It is not there when it is opened: it reports itself lost and is opened again.
    missing: bool,
}

impl WatchedPort {
    fn new(inner: LoopbackPort) -> (WatchedPort, Arc<Mutex<PortState>>) {
        let state = Arc::new(Mutex::new(PortState::default()));
        (WatchedPort { inner, state: state.clone(), missing: false }, state)
    }

    fn missing(inner: LoopbackPort) -> (WatchedPort, Arc<Mutex<PortState>>) {
        let (port, state) = WatchedPort::new(inner);
        (WatchedPort { missing: true, ..port }, state)
    }
}

impl Port for WatchedPort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        let mut s = self.state.lock().unwrap();
        s.opened += 1;
        s.sink = Some(sink.clone());
        if self.missing {
            sink.lost("COM9 fehlt");
        }
        self.inner.open(sink)
    }

    fn send(&mut self, frame: &[u8]) {
        self.inner.send(frame);
    }

    fn service(&mut self, _now: std::time::Instant) -> Result<Option<Duration>, PortError> {
        match self.state.lock().unwrap().service_error.take() {
            Some(text) => Err(PortError::Device(text)),
            None => Ok(Some(Duration::from_millis(200))),
        }
    }

    fn close(&mut self) {
        self.state.lock().unwrap().closed += 1;
        self.inner.close();
    }

    fn set_dama(&mut self, on: bool) {
        self.state.lock().unwrap().dama.push(on);
    }
}

/// The frames of a DAMA master make the core tell the port to send as soon as the channel is
/// free, before the answer goes out; 3 minutes after the master's last frame and 2 s of hold
/// the channel access is as set again.
#[test]
fn a_dama_master_changes_the_channel_access() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (tap, frames) = mpsc::channel();
    let (pa, state) = WatchedPort::new(pa.with_tap(tap));
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.wait("ready", port_status(DeviceStatus::Ready));
    b.wait("ready", port_status(DeviceStatus::Ready));
    // the master's SABM, with the DAMA bit
    let sabm = Frame {
        src: ax25::Callsign::parse("DB0TST").unwrap(),
        dest: ax25::Callsign::parse("DG1FAZ").unwrap(),
        control: ax25::Control::U(ax25::Unnumbered::Sabm),
        cmd: true,
        pf: true,
        v2: true,
        dama: true,
        ..Frame::default()
    };
    let sink = state.lock().unwrap().sink.clone().unwrap();
    sink.frame(sabm.encode());
    a.connected(1);
    assert_eq!(state.lock().unwrap().dama, [true]);
    assert!(frames.try_iter().any(|f| f[14] == 0x73), "UA sent");
    net.advance(Duration::from_secs(181));
    assert_eq!(state.lock().unwrap().dama, [true], "the hold still runs");
    net.advance(Duration::from_secs(2));
    assert_eq!(state.lock().unwrap().dama, [true, false]);
}

/// A port that waits for a free channel with the SABM: it is not repeated meanwhile, but once
/// it has gone out without an answer.
#[test]
fn a_port_that_waits_for_the_channel_holds_the_repeats() {
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let (tap, frames) = mpsc::channel();
    let (pa, state) = WatchedPort::new(pa.with_tap(tap));
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    a.wait("ready", port_status(DeviceStatus::Ready));
    let sink = state.lock().unwrap().sink.clone().unwrap();
    a.connect("DG1FAZ", "DB0TST").unwrap();
    net.settle();
    sink.waiting(true);
    net.advance(Duration::from_secs(19));
    assert_eq!(frames.try_iter().count(), 1, "the SABM, once");
    sink.waiting(false);
    net.advance(Duration::from_secs(19));
    assert!(frames.try_iter().count() > 0);
}

fn port_status(status: DeviceStatus) -> impl Fn(&Event) -> bool {
    move |e| matches!(e, Event::PortStatus { status: s, .. } if *s == status)
}

/// A port is removed and one with the same number added while a connection runs on it (the
/// settings of the device were changed): the connection ends, the other station is told, and
/// the new port works.
#[test]
fn port_replaced_while_connected() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (pa, state) = WatchedPort::new(pa);
    let (pa2, state2) = WatchedPort::new(pa.inner.clone());
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.wait("ready", port_status(DeviceStatus::Ready));
    connect_pair(&mut a, &mut b);

    a.cmd(Command::RemovePort { port: PortId(0) });
    add_port(&a, pa2);
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    a.wait("inactive", port_status(DeviceStatus::Inactive));
    a.wait("init", port_status(DeviceStatus::Init));
    a.wait("ready", port_status(DeviceStatus::Ready));
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    // all of it at once: nothing waited for a timer
    assert_eq!(net.elapsed(), Duration::ZERO);
    // the old port was closed before the new one was opened
    assert_eq!((state.lock().unwrap().closed, state2.lock().unwrap().opened), (1, 1));

    // what the old port still reports is not taken for the new one
    let old = state.lock().unwrap().sink.clone().unwrap();
    old.fail("zu spät");
    old.status(DeviceStatus::Error, "zu spät");
    connect_pair(&mut a, &mut b);
    a.cmd(Command::SendText { channel: ch(1), text: "neuer Port\n".into() });
    b.wait_text(1, OutputKind::Received, "neuer Port\n");
    assert!(!a.log.iter().any(port_status(DeviceStatus::Error)));

    // a port added under a number in use replaces the port that has it
    let (pa3, _, _) = LoopbackPort::pair("A3", "B3");
    add_port(&a, pa3);
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert_eq!(state2.lock().unwrap().closed, 1);
}

/// How a frame came in stands with its station from the first frame on.
#[test]
fn a_frame_and_its_signal() {
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let (pa, state) = WatchedPort::new(pa);
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    a.wait("ready", port_status(DeviceStatus::Ready));
    let sink = state.lock().unwrap().sink.clone().unwrap();
    let call = |c: &str| ax25::Callsign::parse(c).unwrap();
    let frame = Frame {
        dest: call("BEACON"),
        src: call("DL1ABC"),
        control: ax25::Unnumbered::Ui.into(),
        pid: 0xF0,
        info: b"hello".to_vec(),
        ..Frame::default()
    };
    let last = paxcore::HeardFrame {
        from: "DL1ABC".into(),
        level: -97,
        quality: 80,
        ..Default::default()
    };
    assert!(sink.frame(frame.encode()) && sink.heard(last));
    a.wait_text(0, OutputKind::MonitorRx, "DL1ABC");
    a.cmd(Command::Heard { request: paxcore::RequestId::default(), revision: 0 });
    match a.wait("heard", |e| matches!(e, Event::Heard { .. })) {
        Event::Heard { stations: Some(s), .. } => {
            let signal = Some(paxcore::HeardSignal { level: -97, quality: 80 });
            assert_eq!((s.len(), s[0].call.as_str(), s[0].signal), (1, "DL1ABC", signal));
        }
        e => panic!("{e:?}"),
    }
}

/// The transport of a port fails (PortSink::fail, or an error of its service): its
/// connections end, the port shows the error and is closed.
#[test]
fn failed_port_ends_its_connections() {
    for by_service in [false, true] {
        let net = TestNet::new();
        let (pa, pb, _) = LoopbackPort::pair("A", "B");
        let (pa, state) = WatchedPort::new(pa);
        let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
        let mut b = station(&net, settings("DB0TST", &[0]), pb);
        connect_pair(&mut a, &mut b);

        if by_service {
            state.lock().unwrap().service_error = Some("Kabel ab".into());
        } else {
            let sink = state.lock().unwrap().sink.clone().unwrap();
            assert!(sink.fail("Kabel ab"));
        }
        match a.wait("error", port_status(DeviceStatus::Error)) {
            Event::PortStatus { detail, info, .. } => {
                assert_eq!((detail.as_str(), info), ("Kabel ab", None));
            }
            _ => unreachable!(),
        }
        assert_eq!(a.disconnected(1), DisconnectReason::Normal);
        assert_eq!(state.lock().unwrap().closed, 1);
        // the port is still there, but nothing goes through it
        assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::DeviceError));
        // no frame told the other station: it finds out when it sends
        b.cmd(Command::SendText { channel: ch(1), text: "noch da?\n".into() });
        assert_eq!(b.disconnected(1), DisconnectReason::LinkFailure);
    }
}

/// The transport of a port has gone and opens itself again (PortSink::lost, a serial port
/// pulled): its links fail without a frame, the port shows the error and takes no connects,
/// and once the transport is ready again the port works with layer 2 started afresh.
#[test]
fn lost_port_comes_back() {
    let net = TestNet::new();
    let (tap_tx, tap) = mpsc::channel();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (pa, state) = WatchedPort::new(pa.with_tap(tap_tx));
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    a.cmd(Command::SendText { channel: ch(1), text: "vorher\n".into() });
    b.wait_text(1, OutputKind::Received, "vorher\n");
    let sink = state.lock().unwrap().sink.clone().unwrap();
    tapped(&tap);
    // how its modem receives, as it said last, for who asks
    let signal = |a: &mut Station| {
        let request = paxcore::RequestId::default();
        a.cmd(Command::SignalStats { request, port: PortId(0) });
        match a.wait("signal", |e| matches!(e, Event::SignalStats { port: PortId(0), .. })) {
            Event::SignalStats { stats, .. } => stats,
            _ => unreachable!(),
        }
    };
    assert_eq!(signal(&mut a), None);
    let stats = paxcore::SignalStats { level: -12, frames: 3, ..Default::default() };
    assert!(sink.signal(stats.clone()));
    assert_eq!(signal(&mut a), Some(stats));
    // the spectrum of what it records, from the line on that is asked for
    let spectrum = |a: &mut Station, from| {
        let request = paxcore::RequestId::default();
        a.cmd(Command::Waterfall { request, port: PortId(0), from });
        match a.wait("waterfall", |e| matches!(e, Event::Waterfall { port: PortId(0), .. })) {
            Event::Waterfall { lines, .. } => lines,
            _ => unreachable!(),
        }
    };
    let lines = |next, lines: &[u8]| {
        let (top, width, marks) = (3000, 2, vec![1200, 2200]);
        paxcore::Waterfall { next, top, width, marks, lines: lines.to_vec() }
    };
    assert_eq!(spectrum(&mut a, 0), None);
    assert!(sink.waterfall(lines(2, &[1, 1, 2, 2])));
    assert!(sink.waterfall(lines(3, &[3, 3])));
    assert_eq!(spectrum(&mut a, 0), Some(lines(3, &[1, 1, 2, 2, 3, 3])));
    assert_eq!(spectrum(&mut a, 2), Some(lines(3, &[3, 3])));

    assert!(sink.lost("COM9 weg - Schnittstelle wird neu geöffnet"));
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    match a.wait("error", port_status(DeviceStatus::Error)) {
        Event::PortStatus { detail, .. } => {
            assert_eq!(detail, "COM9 weg - Schnittstelle wird neu geöffnet");
        }
        _ => unreachable!(),
    }
    assert_eq!(signal(&mut a), None);
    assert_eq!(spectrum(&mut a, 0), None);
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::DeviceError));
    // the transport is kept, no frame went out (the DISC of a link would)
    assert_eq!(state.lock().unwrap().closed, 0);
    // while the transport tries again
    assert!(sink.lost("COM9: nicht gefunden - Schnittstelle wird neu geöffnet"));
    assert!(sink.status(DeviceStatus::Init, "Init - COM9"));
    a.wait("init", port_status(DeviceStatus::Init));
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::DeviceError));
    // what the other station sends meanwhile is not taken
    b.cmd(Command::SendText { channel: ch(1), text: "noch da?\n".into() });
    assert_eq!(b.disconnected(1), DisconnectReason::LinkFailure);
    assert!(tapped(&tap).is_empty());

    // back
    assert!(sink.status(DeviceStatus::Ready, "Bereit - A"));
    a.wait("ready", port_status(DeviceStatus::Ready));
    connect_pair(&mut a, &mut b);
    a.cmd(Command::SendText { channel: ch(1), text: "wieder da\n".into() });
    b.wait_text(1, OutputKind::Received, "wieder da\n");
    assert_eq!(state.lock().unwrap().opened, 1);

    // removed while lost: the transport is closed
    assert!(sink.lost("weg"));
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    a.cmd(Command::RemovePort { port: PortId(0) });
    a.wait("inactive", port_status(DeviceStatus::Inactive));
    net.settle();
    assert_eq!(state.lock().unwrap().closed, 1);
}

/// The transport of a port is not there at the start (a USB adapter the system has not found
/// yet) and is opened later: the links kept go on then. They do not wait for ever, and stay
/// saved if the program ends meanwhile.
#[test]
fn kept_links_wait_for_a_port_that_is_missing() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    let saved = Station::saved(&a.shutdown(true));
    assert_eq!(saved.len(), 1);
    let start = |saved| {
        let (port, state) = WatchedPort::missing(pa2.clone());
        let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
        a.cmd(a.core.devices().add_port(PortId(0), Box::new(port), params(), saved));
        a.wait("error", port_status(DeviceStatus::Error));
        (a, state)
    };
    let gone = |e: &Event| matches!(e, Event::Disconnected { .. });

    // the program ends before the port has come
    let (mut a, _) = start(saved);
    net.advance(Duration::from_secs(10));
    let events = a.shutdown(true);
    assert!(!a.log.iter().chain(&events).any(gone));
    let saved = Station::saved(&events);
    assert_eq!(saved.len(), 1);

    // it comes
    let (mut a, state) = start(saved.clone());
    net.advance(Duration::from_secs(10));
    let sink = state.lock().unwrap().sink.clone().unwrap();
    assert!(sink.status(DeviceStatus::Ready, "Bereit - A"));
    a.wait(
        "restored",
        |e| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected),
    );
    a.cmd(Command::SendText { channel: ch(1), text: "nachher\n".into() });
    b.wait_text(1, OutputKind::Received, "nachher\n");
    assert!(!a.log.iter().chain(&b.log).any(gone));
    a.shutdown(true);

    // it does not
    let (mut a, _) = start(saved);
    net.advance(Duration::from_secs(170));
    assert!(!a.log.iter().any(gone));
    net.advance(Duration::from_secs(20));
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
}

/// A station sets a link up again that the other side still has (it was restarted without its
/// links): the old connection ends and a new one begins.
#[test]
fn link_reset_by_a_new_connect() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    b.cmd(Command::SendText { channel: ch(1), text: "alt\n".into() });
    a.wait_text(1, OutputKind::Received, "alt\n");
    // A ends without a DISC and comes back without its links
    a.shutdown(true);
    assert!(b.log.iter().all(|e| !matches!(e, Event::Disconnected { .. })));

    let mut a2 = station(&net, settings("DG1FAZ", &[0]), pa2);
    connect_pair(&mut a2, &mut b);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    let order: Vec<&str> = b
        .log
        .iter()
        .filter_map(|e| match e {
            Event::Connected { channel: CH1, .. } => Some("connected"),
            Event::Disconnected { channel: CH1, .. } => Some("disconnected"),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["connected", "disconnected", "connected"]);
    a2.cmd(Command::SendText { channel: ch(1), text: "neu\n".into() });
    b.wait_text(1, OutputKind::Received, "neu\n");
}

/// The three levels of a disconnect: after the data, at once, without waiting for the answer.
#[test]
fn disconnect_levels() {
    let net = TestNet::new();
    let (pa, pb, switch) = LoopbackPort::pair("A", "B");
    let (tap_tx, tap) = mpsc::channel();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa.with_tap(tap_tx));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    let kinds = |tap: &mpsc::Receiver<Vec<u8>>| -> Vec<FrameKind> {
        tapped(tap).iter().map(|f| f.kind()).collect()
    };
    // connected, and the SIDs have been exchanged
    let quiet = |a: &mut Station, b: &mut Station| {
        connect_pair(a, b);
        a.advance(Duration::from_secs(5));
        kinds(&tap);
    };
    quiet(&mut a, &mut b);

    // first level: the DISC follows the data, once they are acknowledged
    a.cmd(Command::SendText { channel: ch(1), text: "noch schnell\n".into() });
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.pump();
    assert_eq!(kinds(&tap), [FrameKind::I], "no DISC while the data is on its way");
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert!(b.text(1, OutputKind::Received).contains("noch schnell\n"));
    assert_eq!(kinds(&tap), [FrameKind::DISC]);
    assert!(!a.log.iter().any(|e| matches!(e, Event::DisconnectAgain { .. })));

    // second level: the DISC goes out at once, whatever waits; the other station is gone
    quiet(&mut a, &mut b);
    switch.set_down(true);
    a.cmd(Command::SendText { channel: ch(1), text: "ins Leere\n".into() });
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.pump();
    assert_eq!(kinds(&tap), [FrameKind::I]);
    let before = net.elapsed();
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.wait("the sound again", |e| matches!(e, Event::DisconnectAgain { channel: CH1 }));
    assert_eq!(kinds(&tap), [FrameKind::DISC]);
    assert!(a.log.iter().filter(|e| matches!(e, Event::Disconnected { .. })).count() == 1);
    // third level: the connection ends without the answer
    a.cmd(Command::Disconnect { channel: ch(1) });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(net.elapsed(), before, "neither level waited for anything");
    assert_eq!(kinds(&tap), []);
    assert_eq!(a.log.iter().filter(|e| matches!(e, Event::DisconnectAgain { .. })).count(), 1);
}

/// The end of the program without keeping the links: every link gets its DISC.
#[test]
fn shutdown_without_keeping_links_sends_disc() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (tap_tx, tap) = mpsc::channel();
    let (pa, state) = WatchedPort::new(pa.with_tap(tap_tx));
    let mut a = station(&net, settings("DG1FAZ", &[1, 2]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(2));
    a.connected(2);
    tapped(&tap);

    let events = a.shutdown(false);
    assert!(matches!(events.last(), Some(Event::Stopped { .. })));
    assert!(!events.iter().any(|e| matches!(e, Event::LinksSaved { links: _ })));
    let mut ended: Vec<usize> = events
        .iter()
        .filter_map(|e| match e {
            Event::Disconnected { channel, reason: DisconnectReason::Normal } => {
                Some(channel.get())
            }
            _ => None,
        })
        .collect();
    ended.sort_unstable();
    assert_eq!(ended, [1, 2]);
    let mut discs: Vec<String> = tapped(&tap)
        .iter()
        .filter(|f| f.kind() == FrameKind::DISC)
        .map(|f| format!("{}>{}", f.src, f.dest))
        .collect();
    discs.sort();
    assert_eq!(discs, ["DG1FAZ-1>DB0TST", "DG1FAZ-2>DB0TST"]);
    assert_eq!(state.lock().unwrap().closed, 1);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(2), DisconnectReason::Normal);
    assert!(!a.core.send(Command::SetChannels { channels: 3 }), "the core has ended");
}

/// While a port is opened, what was asked of it waits, and what was asked after that too; the
/// core goes on with everything else.
#[test]
fn commands_wait_for_a_port_that_opens() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    // the open takes its time
    a.core.hold_jobs(true);
    add_port(&a, pa);
    a.wait("init", port_status(DeviceStatus::Init));
    a.cmd(Command::SetChannels { channels: 5 });
    a.wait("channels", |e| matches!(e, Event::Channels { count: 5 }));
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0TST".into(),
    });
    a.cmd(Command::SetChannels { channels: 6 });
    a.advance(Duration::from_secs(30));
    assert_eq!(a.core.jobs(), 1);
    let waiting = |e: &Event| {
        matches!(e, Event::ConnectResult { .. } | Event::Channels { count: 6 })
            || port_status(DeviceStatus::Ready)(e)
    };
    assert!(!a.log.iter().any(waiting), "{:#?}", a.log);

    assert!(a.core.run_job());
    a.pump();
    let order: Vec<&Event> = a.log.iter().filter(|e| waiting(e)).collect();
    assert!(
        matches!(
            order[..],
            [
                Event::PortStatus { .. },
                Event::ConnectResult { channel: Some(CH1), result: Ok(()), .. },
                Event::Channels { count: 6 }
            ]
        ),
        "{order:#?}"
    );
    a.connected(1);
    b.connected(1);
}

/// `//COMP ON` over the air: both stations pack, the text arrives as it was, in fewer bytes.
#[test]
fn compressed_link() {
    struct Commands;
    impl paxcore::RemoteCommands for Commands {
        fn command(&mut self, _line: &[u8], _io: &mut paxcore::ProtocolIo) {}
        fn compression(&mut self, _io: &mut paxcore::ProtocolIo) -> bool {
            true
        }
    }
    struct Ext;
    impl paxcore::Extensions for Ext {
        fn remote_commands(
            &self,
            _info: &paxcore::ConnectionInfo,
        ) -> Option<Box<dyn paxcore::RemoteCommands>> {
            Some(Box::new(Commands))
        }
    }
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (tx, tap) = mpsc::channel();
    let mut a = station_ext(&net, settings("DG1FAZ", &[1]), pa.with_tap(tx), Arc::new(Ext));
    let mut b = station_ext(&net, settings("DB0TST", &[0]), pb, Arc::new(Ext));
    connect_pair(&mut a, &mut b);
    let send = |s: &Station, text: &str| {
        s.cmd(Command::SendText { channel: CON1, text: text.into() });
    };
    send(&a, "//COMP ON\n");
    a.wait_text(1, OutputKind::Received, "//COMP 1\n");
    b.wait_text(1, OutputKind::Info, "Kompression eingeschaltet.");
    a.wait_text(1, OutputKind::Info, "Kompression eingeschaltet.");
    tapped(&tap);

    let long = "Der Digi laeuft seit gestern wieder, die Antenne ist neu. ".repeat(40) + "Ende";
    send(&a, &format!("{long}\n"));
    send(&b, "Danke fuer die Nachricht\n");
    a.wait_text(1, OutputKind::Received, "Danke fuer die Nachricht\n");
    b.wait("the text", |e| {
        matches!(e, Event::Output { kind: OutputKind::Received, text, .. } if text.contains("Ende"))
    });
    // (wrapped at 78 characters)
    let got = b.text(1, OutputKind::Received);
    let words = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    assert!(words(&got).ends_with(&words(&long)), "{got}");
    let bytes: usize = tapped(&tap).iter().map(|f| f.info.len()).sum();
    assert!(bytes * 4 < long.len() * 3, "{bytes} of {}", long.len());
}

/// A port removed before it has been opened is not opened any more.
#[test]
fn port_removed_before_it_opens() {
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let (pa, state) = WatchedPort::new(pa);
    let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    a.core.hold_jobs(true);
    add_port(&a, pa);
    a.cmd(Command::RemovePort { port: PortId(0) });
    a.wait("inactive", port_status(DeviceStatus::Inactive));
    // nothing is there to connect on
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::NoDevice));
    assert!(a.core.run_job());
    a.advance(Duration::from_secs(5));
    assert_eq!(a.core.jobs(), 0);
    assert_eq!(state.lock().unwrap().opened, 0);
    assert!(!a.log.iter().any(port_status(DeviceStatus::Ready)), "{:#?}", a.log);
}

/// A file the extensions send as two parts, or refuse.
struct SendExt;

/// A part of a file to send that does nothing.
struct Part(String);

impl paxcore::Protocol for Part {
    fn name(&self) -> &str {
        "test-part"
    }

    fn receive(&mut self, _data: &[u8], _io: &mut paxcore::ProtocolIo) -> paxcore::Flow {
        paxcore::Flow::Continue
    }

    fn send_name(&self) -> Option<String> {
        Some(self.0.clone())
    }
}

impl paxcore::Extensions for SendExt {
    fn send_file(
        &self,
        file: paxcore::SendFile,
        info: &paxcore::ConnectionInfo,
    ) -> paxcore::SendWork {
        let call = info.call.clone();
        Box::new(move || {
            let paxcore::SendSource::Data { name, .. } = file.source else { unreachable!() };
            if name == "kaputt" {
                return Err(format!("{name} geht nicht an {call}"));
            }
            Ok(vec![Box::new(Part(format!("{name}.1"))), Box::new(Part(format!("{name}.2")))])
        })
    }
}

/// K-16: the parts of a file are made on the worker, not in the core thread; once they are
/// there, a connection that has ended meanwhile does not get them.
#[test]
fn files_to_send_are_made_on_the_worker() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, Arc::new(SendExt));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    a.core.hold_jobs(true);
    a.cmd(Command::SendFile { channel: ch(1), file: text_file("bild") });
    a.advance(Duration::from_millis(100));
    assert!(!a.log.iter().any(|e| matches!(e, Event::SendQueue { .. })), "only once made");
    assert_eq!(a.core.jobs(), 1);
    a.core.run_job();
    a.wait("queue", |e| {
        matches!(e, Event::SendQueue { channel: CH1, files, waiting: 1 } if files == &["bild.1", "bild.2"])
    });
    // made for a connection that has ended
    a.cmd(Command::SendFile { channel: ch(1), file: text_file("spaet") });
    a.advance(Duration::from_millis(100));
    a.cmd(Command::Disconnect { channel: ch(1) });
    a.wait("gone", |e| {
        matches!(e, Event::Channel { info: i } if i.channel == 1 && i.status == ConnStatus::Disconnected)
    });
    a.log.clear();
    while a.core.jobs() > 0 {
        a.core.run_job();
    }
    a.advance(Duration::from_millis(100));
    let late = |e: &Event| matches!(e, Event::SendQueue { files, .. } if files.iter().any(|f| f.starts_with("spaet")));
    assert!(!a.log.iter().any(late), "{:#?}", a.log);
}

/// A file to send goes to the extensions with the connection; what they make is queued, what
/// they refuse is told.
#[test]
fn files_to_send_are_made_by_the_extensions() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, Arc::new(SendExt));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    a.cmd(Command::SendFile { channel: ch(1), file: text_file("kaputt") });
    a.wait(
        "message",
        |e| matches!(e, Event::Message { text: m } if m == "kaputt geht nicht an DB0TST"),
    );
    a.cmd(Command::SendFile { channel: ch(1), file: text_file("bild") });
    a.wait("queue", |e| {
        matches!(e, Event::SendQueue { channel: CH1, files, waiting: 1 } if files == &["bild.1", "bild.2"])
    });
}

/// The station database of the extensions: a repository behind a mutex.
#[derive(Default)]
struct StationExt(std::sync::Mutex<stationdb::Repository>, Saves);

/// The saves asked for (`end` of each), and whether they fail.
#[derive(Default)]
struct Saves {
    asked: std::sync::Mutex<Vec<bool>>,
    fail: std::sync::atomic::AtomicBool,
}

impl paxcore::Extensions for StationExt {
    fn save(&self, end: bool) -> Result<(), String> {
        self.1.asked.lock().unwrap().push(end);
        match self.1.fail.load(std::sync::atomic::Ordering::SeqCst) {
            true => Err("Platte voll".into()),
            false => Ok(()),
        }
    }

    fn stations(&self) -> Vec<paxcore::Station> {
        let mut db = self.0.lock().unwrap();
        db.take_changes();
        db.sorted().into_iter().cloned().collect()
    }

    fn station_changes(&self) -> Vec<(String, Option<paxcore::Station>)> {
        self.0.lock().unwrap().take_changes()
    }

    fn put_station(&self, station: paxcore::Station) {
        self.0.lock().unwrap().put(station);
    }

    fn delete_station(&self, call: &str) {
        self.0.lock().unwrap().delete(call);
    }

    fn station_type(&self, call: &str) -> Option<paxcore::StationType> {
        self.0.lock().unwrap().station_type(call)
    }
}

/// In a convers an empty line goes out after 25 minutes without an own one; it is not shown.
#[test]
fn an_empty_line_every_25_minutes_in_a_convers() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[0]), settings("DB0TST", &[0]));
    connect_pair(&mut a, &mut b);
    let minutes = |n: u64| Duration::from_secs(n * 60);
    let got = |b: &mut Station| {
        b.pump();
        std::mem::take(&mut b.log)
            .iter()
            .filter_map(|e| match e {
                Event::Output { channel, kind: OutputKind::Received, text }
                    if channel.index() == 1 =>
                {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect::<String>()
    };
    // no convers yet
    a.advance(minutes(60));
    assert_eq!(got(&mut b), "");
    b.cmd(Command::SendText {
        channel: ch(1),
        text: "conversd @ db0tst - Type /HELP for help.\n".into(),
    });
    a.wait_text(1, OutputKind::Received, "/HELP");
    a.advance(minutes(24));
    assert_eq!(got(&mut b), "");
    a.advance(minutes(2));
    assert_eq!(got(&mut b), "\n");
    a.advance(minutes(25));
    assert_eq!(got(&mut b), "\n");
    assert_eq!(a.text(1, OutputKind::Sent), "");
    // an own line: the time begins again
    a.advance(minutes(12));
    a.cmd(Command::SendText { channel: ch(1), text: "hey\n".into() });
    a.advance(minutes(24));
    assert_eq!(got(&mut b), "hey\n");
    a.advance(minutes(2));
    assert_eq!(got(&mut b), "\n");
}

/// The type of a station set while it is connected counts at once; other changes of the
/// station leave the type recognized alone, and back on automatic it is that one again.
#[test]
fn a_station_type_set_counts_for_the_connection_there_is() {
    use paxcore::StationType::{Box, Convers, Digi, Terminal, Unknown};
    let ext = Arc::new(StationExt::default());
    ext.0.lock().unwrap().add("DB0TST").unwrap();
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, ext.clone());
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    b.cmd(Command::SendText { channel: ch(1), text: "PaxNet\n".into() });
    let is = |t| move |e: &Event| matches!(e, Event::Channel { info: i } if i.channel == 1 && i.station_type == t);
    a.wait("recognized", is(Digi));
    let set = |a: &Station, station_type, name: &str| {
        let new = paxcore::Station::new("DB0TST");
        a.cmd(Command::PutStation {
            station: paxcore::Station { station_type, name: name.into(), ..new },
        });
    };
    let told = |a: &Station| a.log.iter().any(|e| matches!(e, Event::Channel { .. }));
    // another station, and the name of this one
    a.log.clear();
    let other = paxcore::Station { station_type: Box, ..paxcore::Station::new("DB0TST-8") };
    a.cmd(Command::PutStation { station: other });
    set(&a, Unknown, "Digi");
    a.advance(Duration::from_millis(100));
    assert!(!told(&a), "{:#?}", a.log);
    set(&a, Convers, "Digi");
    a.wait("convers", is(Convers));
    set(&a, Terminal, "Digi");
    a.wait("terminal", is(Terminal));
    set(&a, Unknown, "Digi");
    a.wait("recognized again", is(Digi));
    // the station deleted: automatic too
    set(&a, Box, "Digi");
    a.wait("mailbox", is(Box));
    a.cmd(Command::DeleteStation { call: "DB0TST".into() });
    a.wait("deleted", is(Digi));
}

/// The core tells the UI the stations at its start and each change after, whoever made it;
/// the UI's changes go to the extensions.
#[test]
fn the_ui_learns_the_stations_and_their_changes() {
    let ext = Arc::new(StationExt::default());
    ext.0.lock().unwrap().add("DB0ABC").unwrap();
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, ext.clone());
    a.wait(
        "all stations",
        |e| matches!(e, Event::Stations { stations: s } if s.len() == 1 && s[0].call == "DB0ABC"),
    );
    a.log.clear();
    // changed elsewhere (a remote command)
    ext.0.lock().unwrap().update("DB0ABC", |e| e.name = "Box".into());
    a.wait("changed", |e| {
        matches!(e, Event::Station { call, station: Some(s) } if call == "DB0ABC" && s.name == "Box")
    });
    // by the UI: put, again unchanged (nothing told), deleted
    let new = paxcore::Station { name: "Neu".into(), ..paxcore::Station::new("DL1NEW") };
    a.cmd(Command::PutStation { station: new.clone() });
    a.wait("put", |e| matches!(e, Event::Station { call, station: Some(_) } if call == "DL1NEW"));
    a.cmd(Command::PutStation { station: new });
    a.cmd(Command::DeleteStation { call: "DB0ABC".into() });
    a.wait("deleted", |e| matches!(e, Event::Station { call, station: None } if call == "DB0ABC"));
    let told =
        a.log.iter().filter(|e| matches!(e, Event::Station { call, .. } if call == "DL1NEW"));
    assert_eq!(told.count(), 1, "{:#?}", a.log);
    assert_eq!(ext.0.lock().unwrap().name("DL1NEW"), "Neu");
}

/// The core writes the station database in its first round, after each change and at its
/// end; a write that fails is told.
#[test]
fn the_core_saves_the_stations() {
    let ext = Arc::new(StationExt::default());
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, ext.clone());
    a.advance(Duration::from_secs(1));
    let asked = || std::mem::take(&mut *ext.1.asked.lock().unwrap());
    assert_eq!(asked(), [false], "once at the start, not in every round");
    ext.1.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    a.cmd(Command::PutStation { station: paxcore::Station::new("DL1NEW") });
    a.wait("told", |e| matches!(e, Event::StationsNotSaved { error: t } if t == "Platte voll"));
    a.advance(Duration::from_secs(1));
    assert_eq!(asked(), [false], "tried again only with the next change");
    let events = a.core.shutdown(false);
    assert_eq!(asked(), [true]);
    assert!(
        events.iter().any(|e| matches!(e, Event::StationsNotSaved { error: _ })),
        "{events:#?}"
    );
}

/// Records the channel states the core tells the extensions.
#[derive(Default)]
struct ChannelExt(std::sync::Mutex<Vec<(usize, ConnStatus)>>);

impl paxcore::Extensions for ChannelExt {
    fn channel_changed(&self, info: &paxcore::ChannelInfo) {
        self.0.lock().unwrap().push((info.channel.get(), info.status));
    }
}

/// The extensions see each channel state the UI gets (the list of `//cstatus`).
#[test]
fn the_extensions_see_the_channel_states() {
    let ext = Arc::new(ChannelExt::default());
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, ext.clone());
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    let told: Vec<(usize, ConnStatus)> = a
        .log
        .iter()
        .filter_map(|e| match e {
            Event::Channel { info: i } => Some((i.channel.get(), i.status)),
            _ => None,
        })
        .collect();
    assert!(told.contains(&(1, ConnStatus::Connected)), "{told:?}");
    assert_eq!(*ext.0.lock().unwrap(), told);
}

/// Text blocks for the keys 2 (for DB0TST only) and 0.
struct KeysExt;

impl paxcore::Extensions for KeysExt {
    fn text_block(&self, kind: paxcore::TextKind, call: &str) -> String {
        match kind.key() {
            Some(2) if call == "DB0TST" => "Hallo DB0TST".into(),
            Some(0) => "Ende\r".into(),
            _ => String::new(),
        }
    }
}

/// The core makes the text block of a key for the other station of the channel and sends
/// it with a CR at its end; it tells which keys have a text (Paxon Remote).
#[test]
fn a_text_key_sends_the_block_the_core_makes() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station_ext(&net, settings("DG1FAZ", &[0]), pa, Arc::new(KeysExt));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    a.cmd(Command::TextKeys { request: paxcore::RequestId(1), channel: ch(1) });
    a.wait("no keys", |e| matches!(e, Event::TextKeys { keys, .. } if keys.is_empty()));
    connect_pair(&mut a, &mut b);
    a.cmd(Command::TextKeys { request: paxcore::RequestId(2), channel: ch(1) });
    a.wait("the keys", |e| {
        matches!(e, Event::TextKeys { request: paxcore::RequestId(2), keys, .. } if *keys == [2, 0])
    });
    a.cmd(Command::SendTextKey { channel: ch(1), key: 5 });
    a.cmd(Command::SendTextKey { channel: ch(1), key: 2 });
    a.cmd(Command::SendTextKey { channel: ch(1), key: 0 });
    b.wait_text(1, OutputKind::Received, "Hallo DB0TST\nEnde\n");
}

/// The devices of the computer are looked for on the worker, not in the core thread, and
/// told when found.
#[test]
fn the_core_lists_the_hardware() {
    let net = TestNet::new();
    let (pa, _pb, _) = LoopbackPort::pair("A", "B");
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    a.advance(Duration::from_millis(100));
    a.core.hold_jobs(true);
    let hardware = paxcore::Hardware {
        serial_ports: vec!["COM3".into()],
        sound_inputs: vec!["Mikrofon (USB)".into()],
        ..Default::default()
    };
    a.core.devices().set_hardware(hardware.clone());
    a.cmd(Command::ListHardware { request: paxcore::RequestId::default() });
    a.advance(Duration::from_millis(100));
    assert!(!a.log.iter().any(|e| matches!(e, Event::Hardware { .. })), "only once the job ran");
    assert_eq!(a.core.jobs(), 1);
    a.core.run_job();
    a.wait("hardware", |e| matches!(e, Event::Hardware { hardware: h, .. } if *h == hardware));
    // the serial ports alone, as they are now
    let now = vec!["COM3".to_string(), "COM7".to_string()];
    a.core.devices().set_hardware(paxcore::Hardware { serial_ports: now.clone(), ..hardware });
    a.cmd(Command::SerialPorts { request: paxcore::RequestId::default() });
    a.advance(Duration::from_millis(100));
    a.core.run_job();
    a.wait("ports", |e| matches!(e, Event::SerialPorts { ports, .. } if *ports == now));
}

/// Text to send as a file.
fn text_file(name: &str) -> paxcore::SendFile {
    paxcore::SendFile {
        source: paxcore::SendSource::Data { name: name.into(), data: b"Hallo".to_vec() },
        protocol: paxcore::SendProtocol::Text,
        text_before: None,
        text_after: None,
        part_kb: None,
    }
}

/// Every command for a channel or a port that does not exist, or a channel without a
/// connection, is ignored; a connect is answered.
#[test]
fn commands_for_missing_channels_and_ports() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[0]), settings("DB0TST", &[0]));
    connect_pair(&mut a, &mut b);
    // the SIDs have been exchanged
    a.advance(Duration::from_secs(5));
    a.log.clear();
    // channel 2 exists and is free, channel 39 and port 9 do not exist
    for channel in [ch(2), ch(39)] {
        let text = || "ins Nichts\n".to_string();
        for c in [
            Command::Disconnect { channel },
            Command::SendText { channel: channel.into(), text: text() },
            Command::SendTextBlock { channel, text: text() },
            Command::SendCommand { channel, text: text() },
            Command::SendBytes { channel, data: vec![1, 2, 3] },
            Command::Reserve { channel: ch(39), reserved: true },
            Command::SetLocalEcho { channel, on: false },
            Command::SendFile { channel, file: text_file("x") },
            Command::CancelTransfer { channel },
            Command::RemoveWaitingFiles { channel },
            Command::PactorBreakIn { channel },
            Command::PactorChangeOver { channel },
        ] {
            a.cmd(c);
        }
    }
    a.cmd(Command::RemovePort { port: PortId(9) });
    a.cmd(Command::SetParams { port: PortId(9), params: params() });
    a.cmd(Command::SetInitCommands { port: PortId(9), lines: vec!["K".into()] });
    a.cmd(Command::SetDeinitCommands { port: PortId(9), lines: vec!["K".into()] });
    a.cmd(Command::SetKeepalive { port: PortId(9), seconds: 30 });
    // commands of a link port for a frame port
    a.cmd(Command::SetInitCommands { port: PortId(0), lines: vec!["K".into()] });
    a.cmd(Command::SetDeinitCommands { port: PortId(0), lines: vec!["K".into()] });
    a.cmd(Command::PactorBreakIn { channel: ch(1) });
    a.cmd(Command::PactorChangeOver { channel: ch(1) });
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: Some(ch(39)),
        port: PortId(9),
        radio: None,
        my_call: "DG1FAZ".into(),
        path: "DB0TST".into(),
    });
    a.cmd(Command::Connect {
        request: paxcore::RequestId::default(),
        channel: None,
        port: PortId(9),
        radio: Some(RadioId::Port(1)),
        my_call: "DG1FAZ".into(),
        path: "DB0TST".into(),
    });
    a.advance(Duration::from_secs(5));
    b.pump();
    let left: Vec<&Event> =
        a.log.iter().filter(|e| !matches!(e, Event::LinkStatus { .. })).collect();
    assert!(
        matches!(
            left[..],
            [
                Event::ConnectResult { channel: None, result: Err(ConnectError::NoDevice), .. },
                Event::ConnectResult { channel: None, result: Err(ConnectError::NoDevice), .. }
            ]
        ),
        "{left:#?}"
    );
    // the connection on channel 1 has not been touched
    assert!(!b.log.iter().any(|e| matches!(e, Event::Disconnected { .. })));
    a.cmd(Command::SendText { channel: ch(1), text: "noch da\n".into() });
    b.wait_text(1, OutputKind::Received, "noch da\n");
    assert!(!b.text(1, OutputKind::Received).contains("Nichts"));
}

/// Records the complete received lines of every connection.
struct LinesExt {
    lines: Arc<Mutex<Vec<Vec<u8>>>>,
}

struct LineLog(Arc<Mutex<Vec<Vec<u8>>>>);

impl paxcore::LineWatcher for LineLog {
    fn line(&mut self, line: &[u8], _io: &mut paxcore::ProtocolIo) {
        self.0.lock().unwrap().push(line.to_vec());
    }
}

impl paxcore::Extensions for LinesExt {
    fn line_watcher(&self, _: &paxcore::ConnectionInfo) -> Option<Box<dyn paxcore::LineWatcher>> {
        Some(Box::new(LineLog(self.lines.clone())))
    }
}

/// A station that logs the received lines (port 0 is `port`) and the log.
fn line_logger(
    net: &TestNet,
    s: Settings,
    port: impl Port + 'static,
) -> (Station, Arc<Mutex<Vec<Vec<u8>>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let st = station_ext(net, s, port, Arc::new(LinesExt { lines: lines.clone() }));
    (st, lines)
}

#[test]
fn sid_split_across_two_frames() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (mut a, lines) = line_logger(&net, settings("DG1FAZ", &[0]), pa);
    let mut sb = settings("DB0TST", &[0]);
    // B sends its SID by hand, and shows the one of A
    sb.send_sid = false;
    sb.hide_received_sid = false;
    let mut b = station(&net, sb, pb);
    connect_pair(&mut a, &mut b);
    // two I frames: the SID breaks after its second dash
    b.cmd(Command::SendBytes { channel: ch(1), data: b"{FBB-7.0-".to_vec() });
    b.cmd(Command::SendBytes { channel: ch(1), data: b"ABDFHM$}\rHallo\r".to_vec() });
    a.wait_text(1, OutputKind::Received, "Hallo\n");
    // hidden in A, Didadit taken from its features, answered with the SID of A
    assert_eq!(a.text(1, OutputKind::Received), "Hallo\n");
    a.wait("didadit", |e| {
        matches!(e, Event::Channel { info: i } if i.channel == 1 && i.bin_mode == Some(paxcore::BinaryProtocol::Didadit))
    });
    b.wait_text(1, OutputKind::Received, "{Paxon-3.7-");
    // the line after the SID is a line of its own
    assert_eq!(*lines.lock().unwrap(), [b"Hallo\r".to_vec()]);
}

#[test]
fn overlong_line_without_cr_keeps_its_end() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (mut a, lines) = line_logger(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    // 10 000 bytes without a CR, then the end of the line
    let long: Vec<u8> = (0..10_000u32).map(|i| b'a' + (i % 26) as u8).collect();
    b.cmd(Command::SendBytes { channel: ch(1), data: long.clone() });
    b.cmd(Command::SendBytes { channel: ch(1), data: b"!\r".to_vec() });
    a.wait_text(1, OutputKind::Received, "!\n");
    // the console shows all of it
    let shown = a.text(1, OutputKind::Received);
    assert!(shown.ends_with(&format!("{}!\n", String::from_utf8(long.clone()).unwrap())));
    // the line handed on keeps the last 8192 bytes before the piece with the CR
    // (MaxTextLineLength, cut only while the line is open, as in Delphi)
    let lines = lines.lock().unwrap();
    let line = lines.last().expect("a line");
    assert_eq!(line.len(), 8194);
    let mut end = long[long.len() - 8192..].to_vec();
    end.extend_from_slice(b"!\r");
    assert_eq!(*line, end);
}

#[test]
fn peer_with_crlf_line_ends() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (mut a, lines) = line_logger(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    a.advance(Duration::from_secs(5));
    lines.lock().unwrap().clear();
    b.cmd(Command::SendBytes { channel: ch(1), data: b"Zeile 1\r\nZeile 2\r\n".to_vec() });
    b.cmd(Command::SendBytes { channel: ch(1), data: b"Zeile 3\r\n".to_vec() });
    a.wait_text(1, OutputKind::Received, "Zeile 3\n");
    // the console drops the LF
    assert!(a.text(1, OutputKind::Received).ends_with("Zeile 1\nZeile 2\nZeile 3\n"));
    // and so do the lines handed on: what counts at the start of a line stands there
    assert_eq!(
        *lines.lock().unwrap(),
        [b"Zeile 1\r".to_vec(), b"Zeile 2\r".to_vec(), b"Zeile 3\r".to_vec()]
    );
}

#[test]
fn ssid_choice_until_no_ssid() {
    let net = TestNet::new();
    let (pa, _pb, switch) = LoopbackPort::pair("A", "B");
    // nobody answers: the connects stay in link setup
    switch.set_down(true);
    let mut s = settings("DG1FAZ", &[1, 2]);
    s.channels = 20;
    let mut a = station(&net, s, pa);
    // a call without own SSIDs: 0 to 15 one after the other
    for ch in 1..=16 {
        assert_eq!(a.connect("dl1abc", "DB0TST"), Ok(ch));
    }
    assert_eq!(a.connect("DL1ABC", "DB0TST"), Err(ConnectError::NoSsid));
    let calls: Vec<String> = a
        .log
        .iter()
        .filter_map(|e| match e {
            Event::Channel { info: i } if i.status == ConnStatus::Connecting => {
                Some(i.my_call.clone())
            }
            _ => None,
        })
        .fold(Vec::new(), |mut v, c| {
            if !v.contains(&c) {
                v.push(c);
            }
            v
        });
    let want: Vec<String> = std::iter::once("DL1ABC".to_string())
        .chain((1..16).map(|s| format!("DL1ABC-{s}")))
        .collect();
    assert_eq!(calls, want);
    // with an SSID only this one
    assert_eq!(a.connect("DL1ABC-5", "DB0TST"), Err(ConnectError::NoSsid));
    // another station: the SSIDs are free for it
    assert_eq!(a.connect("DL1ABC-5", "DB0XYZ"), Ok(17));
    // an own call: its SSIDs, lower case too
    assert_eq!(a.connect("dg1faz", "DB0TST"), Ok(18));
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(19));
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Err(ConnectError::NoSsid));
    // a call that is none
    assert_eq!(a.connect("DG1FAZ-16", "DB0TST"), Err(ConnectError::Unknown));
}

#[test]
fn an_ssid_no_connection_uses_comes_first() {
    let net = TestNet::new();
    let (pa, _pb, switch) = LoopbackPort::pair("A", "B");
    switch.set_down(true);
    let mut a = station(&net, settings("DG1FAZ", &[1, 2, 3]), pa);
    // other stations: each connection its own SSID, then the first again
    for (ch, to) in [(1, "DB0TST"), (2, "DB0BLO"), (3, "DB0AVH-7"), (4, "DB0ABC")] {
        assert_eq!(a.connect("DG1FAZ", to), Ok(ch));
    }
    // the same station: an SSID not connected to it
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(5));
    // given with SSID: this one, also where another connection uses it
    assert_eq!(a.connect("DG1FAZ-2", "DB0XYZ"), Ok(6));
    let mut calls: Vec<(usize, String)> = Vec::new();
    for e in &a.log {
        if let Event::Channel { info: i } = e
            && i.status == ConnStatus::Connecting
            && !calls.iter().any(|(c, _)| i.channel == *c)
        {
            calls.push((i.channel.get(), i.my_call.clone()));
        }
    }
    let want = ["DG1FAZ-1", "DG1FAZ-2", "DG1FAZ-3", "DG1FAZ-1", "DG1FAZ-2", "DG1FAZ-2"];
    let got: Vec<&str> = calls.iter().map(|(_, m)| m.as_str()).collect();
    assert_eq!(got, want);
}

/// Receive flow control as in Paxon: while the UI does not take the received data (32 blocks
/// waiting), the link reports busy (RNR) and takes no more; once taken, it goes on (RR).
#[test]
fn link_busy_while_the_ui_takes_nothing() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let (tx, tap) = mpsc::channel();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa.with_tap(tx));
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    b.cmd(Command::SetLocalEcho { channel: ch(1), on: false });
    a.pump();
    tapped(&tap);
    // 200 frames of data; A's UI stands still meanwhile
    let line = format!("{}\n", "x".repeat(MAX_INFO - 1));
    let text = line.repeat(200);
    b.cmd(Command::SendText { channel: ch(1), text: text.clone() });
    net.advance(Duration::from_secs(30));
    let sent = tapped(&tap);
    assert!(sent.iter().any(|f| f.kind() == FrameKind::RNR), "A reports busy");
    let held = a.core.take_events();
    let received = |events: &[Event]| -> usize {
        events
            .iter()
            .filter(|e| {
                matches!(e, Event::Output { channel: CON1, kind: OutputKind::Received, .. })
            })
            .count()
    };
    let n = received(&held);
    assert!((32..=40).contains(&n), "A has taken about 32 frames only: {n}");
    a.log.extend(held);
    // the UI takes the data again: the link goes on and all arrives
    a.wait_text(1, OutputKind::Received, &text);
    let sent = tapped(&tap);
    let last_rnr = sent.iter().rposition(|f| f.kind() == FrameKind::RNR);
    let last_rr = sent.iter().rposition(|f| f.kind() == FrameKind::RR);
    assert!(
        last_rr > last_rnr,
        "A ends with RR: {:?}",
        sent.iter().map(|f| f.kind()).collect::<Vec<_>>()
    );
}

/// The layer 2 parameters a new device stores are the defaults of layer 2 (the two crates
/// know nothing of each other).
#[test]
fn device_defaults_are_the_layer_2_defaults() {
    assert_eq!(
        ax25::Params::parse(devices::DEFAULT_AX25_PARAMS),
        ax25::Params::parse(ax25::DEFAULT_PARAMS_TEXT)
    );
}

/// A port is lent while the links kept still wait for it, because it is being opened or its
/// transport is not there: they end, and none goes on where another core has layer 2.
#[test]
fn kept_links_end_with_a_port_lent_before_it_is_there() {
    let net = TestNet::new();
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = station(&net, settings("DG1FAZ", &[0]), pa);
    let mut b = station(&net, settings("DB0TST", &[0]), pb);
    connect_pair(&mut a, &mut b);
    let saved = Station::saved(&a.shutdown(true));
    assert_eq!(saved.len(), 1);
    let on =
        |e: &Event| matches!(e, Event::Channel { info: i } if i.status == ConnStatus::Connected);

    // its transport is not there
    let (port, state) = WatchedPort::missing(pa2.clone());
    let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    a.cmd(a.core.devices().add_port(PortId(0), Box::new(port), params(), saved.clone()));
    a.wait("error", port_status(DeviceStatus::Error));
    a.core.lent(vec![PortId(0)]);
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    let sink = state.lock().unwrap().sink.clone().unwrap();
    assert!(sink.status(DeviceStatus::Ready, "Bereit - A"));
    a.wait("ready", port_status(DeviceStatus::Ready));
    a.advance(Duration::from_secs(5));
    assert!(!a.log.iter().any(on), "{:#?}", a.log);
    a.shutdown(false);

    // it is being opened
    let mut a = Station::new(&net, settings("DG1FAZ", &[0]), Arc::new(NoExtensions));
    a.core.hold_jobs(true);
    a.cmd(a.core.devices().add_port(PortId(0), Box::new(pa2), params(), saved));
    a.pump();
    a.core.lent(vec![PortId(0)]);
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    a.core.hold_jobs(false);
    a.wait("ready", port_status(DeviceStatus::Ready));
    a.advance(Duration::from_secs(5));
    assert!(!a.log.iter().any(on), "{:#?}", a.log);
}
