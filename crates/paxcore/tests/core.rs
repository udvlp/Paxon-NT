//! Two cores connected through a loopback port: connect, text both ways, disconnect, refused
//! connects, link failure, monitor, several channels, links kept across a restart.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ax25::Params;
use paxcore::{
    Command, ConnStatus, ConnectError, CoreHandle, DisconnectReason, Event, IncomingConnect,
    LoopbackPort, MyCall, NoExtensions, OutputKind, Settings,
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
        let core = CoreHandle::spawn(
            s,
            ext,
            Some(Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            })),
        );
        let st = Station { core, log: Vec::new(), pending: Vec::new(), wakes };
        st.cmd(Command::AddPort {
            port: 0,
            transport: Box::new(port),
            params: params(),
            saved: Vec::new(),
        });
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
                Event::Output { channel: c, kind: k, text } if *c == channel && *k == kind => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn connected(&mut self, channel: usize) {
        self.wait(
            "connected",
            |e| matches!(e, Event::Connected { channel: c, .. } if *c == channel),
        );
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

    fn connect(&mut self, my_call: &str, path: &str) -> Result<usize, ConnectError> {
        self.cmd(Command::Connect {
            channel: None,
            port: 0,
            my_call: my_call.into(),
            path: path.into(),
        });
        match self.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
            Event::ConnectResult { channel, result } => result.map(|_| channel),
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

    let ch = a.connect("DG1FAZ", "db0tst").unwrap();
    assert_eq!(ch, 1);
    a.connected(1);
    b.connected(1);
    a.wait("channel info", |e| matches!(e, Event::Channel(i) if i.status == ConnStatus::Connected && i.call == "DB0TST"));
    b.wait(
        "channel info",
        |e| matches!(e, Event::Channel(i) if i.call == "DG1FAZ-1" && !i.outgoing),
    );
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-1: Verbunden mit DB0TST\n"));

    // greeting; the SID of B is hidden
    a.wait_text(1, OutputKind::Received, "Willkommen bei DB0TST\n");
    assert!(!a.text(1, OutputKind::Received).contains("{Paxon"));

    // A -> B: line ends and umlauts in code page 1252, echo in A
    a.cmd(Command::SendText { channel: 1, text: "Hallo Grüße\r\nzweite Zeile\n".into() });
    b.wait_text(1, OutputKind::Received, "Hallo Grüße\nzweite Zeile\n");
    a.wait_text(1, OutputKind::Sent, "Hallo Grüße\nzweite Zeile\n");
    // the SID of A (answer to B's) is hidden in B
    assert!(
        !b.text(1, OutputKind::Received).contains("{Paxon"),
        "{}",
        b.text(1, OutputKind::Received)
    );

    // B -> A in code page 850, shown as DOS umlauts in A
    b.cmd(Command::SetSendDos { channel: 1, on: true });
    a.cmd(Command::SetShowDos { channel: 1, on: true });
    b.cmd(Command::SendText { channel: 1, text: "Antwort ÄÖÜäöüß\n".into() });
    a.wait_text(1, OutputKind::Received, "Antwort ÄÖÜäöüß\n");

    // a long text in several frames
    let long: String =
        (0..40).map(|i| format!("Zeile {i:02} 0123456789abcdefghijklmnopqrstuvwxyz\n")).collect();
    a.cmd(Command::SendText { channel: 1, text: long.clone() });
    b.wait_text(1, OutputKind::Received, &long);

    a.cmd(Command::Disconnect { channel: 1 });
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    assert_eq!(b.disconnected(1), DisconnectReason::Normal);
    assert!(a.text(1, OutputKind::Status).contains("DG1FAZ-1: Getrennt von DB0TST\n\n"));
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Getrennt von DG1FAZ-1\n\n"));
    assert!(a.wakes.load(Ordering::SeqCst) > 0);
}

#[test]
fn refused_connect() {
    let mut sb = settings("DB0TST", &[0]);
    sb.incoming = IncomingConnect::Busy;
    let (mut a, _b) = pair(settings("DG1FAZ", &[0]), sb);
    let ch = a.connect("DG1FAZ", "DB0TST").unwrap();
    assert_eq!(a.disconnected(ch), DisconnectReason::Busy);
    assert!(a.text(ch, OutputKind::Status).contains("DG1FAZ: Besetzt. Getrennt von DB0TST"));
    assert!(a.log.iter().all(|e| !matches!(e, Event::Connected { .. })));
}

#[test]
fn link_failure() {
    let (pa, pb, switch) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::new(settings("DB0TST", &[0]), pb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    switch.set_down(true);
    a.cmd(Command::SendText { channel: 1, text: "ins Leere\n".into() });
    assert_eq!(a.disconnected(1), DisconnectReason::LinkFailure);
    assert!(a.text(1, OutputKind::Status).contains("Verbindungsfehler. Getrennt von DB0TST"));
    // the status bar saw the link polling
    assert!(
        a.log.iter().any(|e| matches!(e, Event::LinkStatus { status, .. } if status.tries > 0))
    );

    // nobody answers at all
    switch.set_down(false);
    let ch = a.connect("DG1FAZ", "DB0XXX").unwrap();
    assert_eq!(a.disconnected(ch), DisconnectReason::LinkFailure);
}

#[test]
fn monitor() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[0]), settings("DB0TST", &[0]));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: 1, text: "Monitor-Test\n".into() });
    b.wait_text(1, OutputKind::Received, "Monitor-Test\n");
    a.wait_text(0, OutputKind::MonitorTx, "[000: DG1FAZ > DB0TST SABM+]\n");
    a.wait_text(0, OutputKind::MonitorRx, "[000: DB0TST > DG1FAZ UA-]\n");
    b.wait_text(0, OutputKind::MonitorRx, "[000: DG1FAZ > DB0TST SABM+]\n");
    b.wait_text(0, OutputKind::MonitorText, "Monitor-Test\n");

    // without a destination: a message box, no frame
    a.cmd(Command::SendText { channel: 0, text: "ohne Ziel\n".into() });
    match a.wait("message", |e| matches!(e, Event::Message(_))) {
        Event::Message(m) => assert!(m.contains("UI"), "{m}"),
        _ => unreachable!(),
    }

    // UI frames from the monitor channel
    let mut s = settings("DG1FAZ", &[0]);
    s.ui_port = Some(0);
    s.ui_destination = "CQ".into();
    s.ui_my_call = "DG1FAZ".into();
    a.cmd(Command::Settings(s));
    a.cmd(Command::SendText { channel: 0, text: "Hallo alle\n".into() });
    b.wait_text(0, OutputKind::MonitorRx, "[000: DG1FAZ > CQ UI^]\n");
    b.wait_text(0, OutputKind::MonitorText, "Hallo alle\n");

    // the device of port 0 now second in the list: device number 1
    b.cmd(Command::DeviceNumbers(vec![None, Some(0)]));
    a.cmd(Command::SendText { channel: 0, text: "Nummer\n".into() });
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
    a.cmd(Command::SendText { channel: 2, text: "auf Kanal 2\n".into() });
    a.cmd(Command::SendText { channel: 1, text: "auf Kanal 1\n".into() });
    b.wait_text(2, OutputKind::Received, "auf Kanal 2\n");
    b.wait_text(1, OutputKind::Received, "auf Kanal 1\n");
    assert!(!b.text(1, OutputKind::Received).contains("Kanal 2"));
    b.cmd(Command::SendText { channel: 2, text: "zurück\n".into() });
    a.wait_text(2, OutputKind::Received, "zurück\n");

    // B disconnects channel 1 at once (second level)
    b.cmd(Command::Disconnect { channel: 1 });
    b.cmd(Command::Disconnect { channel: 1 });
    // the second level: the sound of the disconnect again
    b.wait("disconnect again", |e| matches!(e, Event::DisconnectAgain { channel: 1 }));
    assert_eq!(a.disconnected(1), DisconnectReason::Normal);
    // channel 1 is free again
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
}

#[test]
fn reserved_channel_is_left_for_the_connect_dialog() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1, 2]), settings("DB0TST", &[0]));
    // the connect dialog of B is open on channel 1: the incoming connect takes channel 2
    b.cmd(Command::Reserve { channel: 1, reserved: true });
    assert_eq!(a.connect("DG1FAZ", "DB0TST"), Ok(1));
    a.connected(1);
    b.connected(2);
    // the dialog closed: channel 1 is free for the next one
    b.cmd(Command::Reserve { channel: 1, reserved: false });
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
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let pa2 = pa.clone();
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::new(settings("DB0TST", &[0]), pb);
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: 1, text: "vorher\n".into() });
    b.wait_text(1, OutputKind::Received, "vorher\n");

    let events = std::mem::replace(
        &mut a.core,
        CoreHandle::spawn(Settings::default(), Arc::new(NoExtensions), None),
    )
    .shutdown(true);
    let saved = events
        .iter()
        .find_map(|e| match e {
            Event::LinksSaved(v) => Some(v.clone()),
            _ => None,
        })
        .expect("links saved");
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].path, "DB0TST");
    assert!(events.iter().all(|e| !matches!(e, Event::Disconnected { .. })));

    let mut a2 = Station {
        core: CoreHandle::spawn(settings("DG1FAZ", &[0]), Arc::new(NoExtensions), None),
        log: Vec::new(),
        pending: Vec::new(),
        wakes: Arc::new(AtomicUsize::new(0)),
    };
    a2.cmd(Command::AddPort { port: 0, transport: Box::new(pa2), params: params(), saved });
    a2.wait("restored", |e| matches!(e, Event::Channel(i) if i.status == ConnStatus::Connected && i.call == "DB0TST"));
    a2.cmd(Command::SendText { channel: 1, text: "nachher\n".into() });
    b.wait_text(1, OutputKind::Received, "nachher\n");
    b.cmd(Command::SendText { channel: 1, text: "auch hier\n".into() });
    a2.wait_text(1, OutputKind::Received, "auch hier\n");
    assert!(b.log.iter().all(|e| !matches!(e, Event::Disconnected { .. })));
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

impl paxcore::Extensions for TestExt {
    fn start_protocol(
        &self,
        line: &[u8],
        _: &paxcore::ConnectionInfo,
    ) -> Option<Box<dyn paxcore::Protocol>> {
        if line.starts_with(b"#BIN#FAIL") {
            return Some(Box::new(Failing));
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
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::with_ext(settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: 1, text: "//panic\n".into() });
    a.cmd(Command::SendText { channel: 1, text: "//echo eins\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: eins\n");
    a.cmd(Command::SendText { channel: 1, text: "#BIN#FAIL\n".into() });
    b.wait("transfer runs", |e| matches!(e, Event::CanCancel { channel: 1, can: true }));
    a.cmd(Command::SendText { channel: 1, text: "daten\n".into() });
    b.wait("transfer ended", |e| matches!(e, Event::CanCancel { channel: 1, can: false }));
    a.cmd(Command::SendText { channel: 1, text: "//echo zwei\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: zwei\n");
}

#[test]
fn hooks() {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::with_ext(settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    // a line of the user is no remote command; the line of a terminal is
    a.cmd(Command::SendText { channel: 1, text: "//echo hallo\n".into() });
    a.wait_text(1, OutputKind::Received, "<Paxon>: hallo\n");

    // the file and, in the same frame, text after it: a remote command
    let mut data = vec![0xA5u8; 600];
    data.extend_from_slice(b"danach\r//echo nachher\r");
    a.cmd(Command::SendText { channel: 1, text: "#BIN#600\n".into() });
    a.cmd(Command::SendBytes { channel: 1, data });
    b.wait_text(1, OutputKind::Info, "600 Bytes empfangen\n");
    b.wait("transfer end", |e| matches!(e, Event::Transfer { progress: None, .. }));
    a.wait_text(1, OutputKind::Received, "#OK#\n");
    b.wait_text(1, OutputKind::Received, "danach\n//echo nachher\n");
    a.wait_text(1, OutputKind::Received, "<Paxon>: nachher\n");
    // back to text
    a.cmd(Command::SendText { channel: 1, text: "wieder Text\n".into() });
    b.wait_text(1, OutputKind::Received, "wieder Text\n");

    // the answer of a remote command shows only with LocalEcho
    a.cmd(Command::SendText { channel: 1, text: "//show eins\n".into() });
    b.wait_text(1, OutputKind::Sent, "eins\n");
    b.cmd(Command::SetLocalEcho { channel: 1, on: false });
    a.cmd(Command::SendText { channel: 1, text: "//show zwei\n".into() });
    a.wait_text(1, OutputKind::Received, "zwei\n");
    b.cmd(Command::SetLocalEcho { channel: 1, on: true });
    a.cmd(Command::SendText { channel: 1, text: "//show drei\n".into() });
    b.wait_text(1, OutputKind::Sent, "drei\n");
    assert!(!b.text(1, OutputKind::Sent).contains("zwei"));
}

/// Files of a remote command go through the send queue one after the other; a header line
/// received while one is sent belongs to it and starts nothing; the header a protocol shows
/// is shown without LocalEcho too.
#[test]
fn send_queue() {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::with_ext(settings("DB0TST", &[0]), pb, Arc::new(TestExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    b.cmd(Command::SetLocalEcho { channel: 1, on: false });
    a.cmd(Command::SendText { channel: 1, text: "//read f\n".into() });
    let queue = |files: &[&str]| {
        let files: Vec<String> = files.iter().map(|s| s.to_string()).collect();
        move |e: &Event| matches!(e, Event::SendQueue { channel: 1, files: f } if *f == files)
    };
    b.wait("both queued", queue(&["f-0-0", "f-0-1"]));
    a.wait_text(1, OutputKind::Received, "#FILE f-0-0\n");
    b.wait_text(1, OutputKind::Sent, "#FILE f-0-0\n");
    // a header line during the send is data of the send
    a.cmd(Command::SendText { channel: 1, text: "#BIN#5\nok\n".into() });
    b.wait("first done", queue(&["f-0-1"]));
    a.wait_text(1, OutputKind::Received, "#FILE f-0-1\n");
    a.cmd(Command::SendText { channel: 1, text: "ok\n".into() });
    b.wait("all done", queue(&[]));
    assert!(!b.text(1, OutputKind::Info).contains("Bytes empfangen"));
}

/// Watches the received lines: "pruefe" hands the work to a thread that answers later.
struct WatchExt;

struct Watcher {
    rx: Option<std::sync::mpsc::Receiver<String>>,
}

impl paxcore::LineWatcher for Watcher {
    fn line(&mut self, line: &[u8], _io: &mut paxcore::ProtocolIo) {
        if line == b"pruefe\r" {
            let (tx, rx) = std::sync::mpsc::channel();
            self.rx = Some(rx);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                let _ = tx.send("geprueft".to_string());
            });
        }
    }

    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn poll(&mut self, io: &mut paxcore::ProtocolIo) {
        if let Some(Ok(t)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.rx = None;
            io.prompt(&t);
        }
    }
}

impl paxcore::Extensions for WatchExt {
    fn line_watcher(&self, _: &paxcore::ConnectionInfo) -> Option<Box<dyn paxcore::LineWatcher>> {
        Some(Box::new(Watcher { rx: None }))
    }
}

#[test]
fn line_watcher_reports_later() {
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::new(settings("DG1FAZ", &[0]), pa);
    let mut b = Station::with_ext(settings("DB0TST", &[0]), pb, Arc::new(WatchExt));
    a.connect("DG1FAZ", "DB0TST").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::SendText { channel: 1, text: "pruefe\n".into() });
    b.wait_text(1, OutputKind::Received, "pruefe\n");
    // no traffic any more: the core asks the watcher on its own
    b.wait_text(1, OutputKind::Info, "<Paxon>: geprueft\n");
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
    let (pa, pb, _) = LoopbackPort::pair("A", "B");
    let mut a = Station::with_ext(settings("DG1FAZ", &[0]), pa, Arc::new(DieboxExt));
    let sb = Settings { greeting: "Hallo^^DG1FAZ^M".into(), ..settings("DB0BOX", &[0]) };
    let mut b = Station::new(sb, pb);
    a.connect("DG1FAZ", "DB0BOX").unwrap();
    a.connected(1);
    b.connected(1);
    // "^^" is a caret, "^M" a CR
    a.wait_text(1, OutputKind::Received, "Hallo^DG1FAZ\n");
    b.cmd(Command::SendText { channel: 1, text: "DieBox 1.9\nLogin: 24.12.26 18:30\n".into() });
    b.wait_text(1, OutputKind::Received, "PRIV 24.12.26 18:30\n");
    // the login is over: later login lines are not answered
    b.cmd(Command::SendText { channel: 1, text: "Login: 24.12.26 18:31\nEnde\n".into() });
    b.wait_text(1, OutputKind::Received, "PRIV 24.12.26 18:30\n");
    a.wait_text(1, OutputKind::Received, "Ende\n");
    a.cmd(Command::SendText { channel: 1, text: "fertig\n".into() });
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
    b.cmd(Command::SendText { channel: 1, text: "Ende\n".into() });
    a.wait_text(1, OutputKind::Received, "Hallo, Ende\n");
}

/// Text blocks go out in code page 1252 also when the channel sends DOS umlauts; typed text is
/// converted.
#[test]
fn text_block_without_dos_umlauts() {
    let (mut a, mut b) = pair(settings("DG1FAZ", &[1]), settings("DB0TST", &[0]));
    a.connect("DG1FAZ", "db0tst").unwrap();
    a.connected(1);
    b.connected(1);
    b.cmd(Command::SetSendDos { channel: 1, on: true });
    b.cmd(Command::SendTextBlock { channel: 1, text: "Grüße\r".into() });
    a.wait_text(1, OutputKind::Received, "Grüße\n");
    // typed: "ü" is 0x81 in code page 850 (437 too), shown as 1252 in A
    b.cmd(Command::SendText { channel: 1, text: "Tschüss\n".into() });
    a.wait_text(1, OutputKind::Received, "Tsch\u{81}ss\n");
    // nothing in channel 0
    b.cmd(Command::SendTextBlock { channel: 0, text: "UI\r".into() });
}

/// The status lines get their gutter image (5 connected, 6 disconnected) and, with Timestamp,
/// a line with date and time.
#[test]
fn status_lines_with_image_and_timestamp() {
    // the timestamp follows the regional settings: fixed (German) ones here
    services::locale::set_current(Some(services::locale::Locale::fixed()));
    let mut sa = settings("DG1FAZ", &[1]);
    sa.timestamp = true;
    let (mut a, mut b) = pair(sa, settings("DB0TST", &[0]));
    a.connect("DG1FAZ", "db0tst").unwrap();
    a.connected(1);
    b.connected(1);
    a.cmd(Command::Disconnect { channel: 1 });
    a.disconnected(1);
    b.disconnected(1);
    // each image right before its status text
    let seq: Vec<String> = a
        .log
        .iter()
        .filter_map(|e| match e {
            Event::GutterImage { channel: 1, image } => Some(format!("[{image}]")),
            Event::Output { channel: 1, kind: OutputKind::Status, text } if text != "\n" => {
                Some(text.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(seq.len(), 4, "{seq:?}");
    assert_eq!(seq[0], "[5]");
    assert_eq!(seq[2], "[6]");
    let date = regex_like_timestamp;
    let lines: Vec<&str> = seq[1].lines().collect();
    assert_eq!(lines[0], "DG1FAZ-1: Verbunden mit DB0TST");
    assert!(date(lines[1]), "{lines:?}");
    let lines: Vec<&str> = seq[3].split('\n').collect();
    assert_eq!(lines[0], "DG1FAZ-1: Getrennt von DB0TST");
    assert!(date(lines[1]), "{lines:?}");
    assert_eq!(&lines[2..], ["", ""]);
    // without Timestamp no such line
    assert!(b.text(1, OutputKind::Status).contains("DB0TST: Getrennt von DG1FAZ-1\n\n"));
}

/// "08.12.2026 14:05:33"
fn regex_like_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 19
        && b.iter().enumerate().all(|(i, &c)| match i {
            2 | 5 => c == b'.',
            10 => c == b' ',
            13 | 16 => c == b':',
            _ => c.is_ascii_digit(),
        })
}
