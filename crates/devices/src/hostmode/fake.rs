//! A fake hostmode TNC for the tests: reads the host's frames, answers like TheFirmware, and
//! lets the test play the other stations (connect answered, incoming link, data, monitor).

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::frame::{self, HostFrame, HostReader, Response};
use super::host::{Port, Timeouts};
use super::*;
use crate::tnc::{Link, pipe};
use crate::{Detail, DeviceEvent, DeviceStatus, ResyncStep, StreamError};

#[derive(Debug, Clone, Default)]
struct Channel {
    my_call: String,
    /// The link (other station).
    path: Option<String>,
    /// A connect not yet answered.
    connecting: Option<String>,
    queue: VecDeque<Response>,
    /// Answers to "G" as they go over the wire, before those of `queue` (broken answers).
    raw: VecDeque<Vec<u8>>,
    /// Data the host sent.
    sent: Vec<Vec<u8>>,
}

pub struct FakeTnc {
    pub hostmode: bool,
    terminal: Vec<u8>,
    /// Answers to lines in terminal mode (an SCS modem, with echo and prompt); empty: silent.
    pub terminal_answers: HashMap<String, String>,
    /// The lines received in terminal mode.
    pub terminal_lines: Vec<String>,
    reader: HostReader,
    pub version: String,
    pub channels: u8,
    pub extended: bool,
    /// Answers for (channel, command) that win over the built-in ones.
    pub custom: HashMap<(u8, String), Response>,
    /// Own calls the other station is connected to already ("STATION ALREADY CONNECTED").
    pub busy_calls: Vec<String>,
    ch: Vec<Channel>,
    /// Every command and data frame from the host.
    pub log: Vec<HostFrame>,
    /// Swallows the next answers (provokes a resync).
    pub drop_answers: usize,
    /// The port refuses the next writes (the bytes do not reach the TNC).
    pub write_errors: usize,
    /// Writes the port has refused.
    pub refused: usize,
    /// The next reads fail (what the TNC sent stays waiting).
    pub read_errors: usize,
    /// Reads that have failed.
    pub failed_reads: usize,
    /// The stream has ended: every read reports it.
    pub closed: bool,
    /// The port has gone (USB adapter pulled): reads and writes fail with a broken pipe, it
    /// cannot be opened.
    pub gone: bool,
    /// Times the port has been opened.
    pub opened: usize,
}

impl FakeTnc {
    pub fn new(channels: u8) -> Self {
        FakeTnc {
            hostmode: true,
            terminal: Vec::new(),
            terminal_answers: HashMap::new(),
            terminal_lines: Vec::new(),
            reader: HostReader::default(),
            version: "TNC2 TheFirmware V2.7".to_string(),
            channels,
            extended: false,
            custom: HashMap::new(),
            busy_calls: Vec::new(),
            ch: vec![Channel::default(); 256],
            log: Vec::new(),
            drop_answers: 0,
            write_errors: 0,
            refused: 0,
            read_errors: 0,
            failed_reads: 0,
            closed: false,
            gone: false,
            opened: 0,
        }
    }

    fn msg(ch: u8, code: u8, text: &str) -> Response {
        Response { channel: ch, code, data: text.as_bytes().to_vec() }
    }

    pub fn input(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for &b in bytes {
            if !self.hostmode {
                self.terminal.push(b);
                if self.terminal.ends_with(b"JHOST1\r") {
                    self.hostmode = true;
                    self.terminal.clear();
                } else if b == b'\r' {
                    let line = latin1(&self.terminal);
                    self.terminal.clear();
                    let line = line.trim_matches(|c: char| c.is_control()).to_string();
                    if !self.terminal_answers.is_empty() {
                        let unknown = "*** ERROR: UNKNOWN COMMAND".to_string();
                        let answer = self.terminal_answers.get(&line).unwrap_or(&unknown);
                        out.extend(format!("{line}\r\n{answer}\r\ncmd: ").into_bytes());
                    }
                    self.terminal_lines.push(line);
                }
                continue;
            }
            if let Some(f) = self.reader.push(b) {
                self.log.push(f.clone());
                let raw = if f.command && f.data.eq_ignore_ascii_case(b"G") {
                    self.ch[f.channel as usize].raw.pop_front()
                } else {
                    None
                };
                let r = raw.unwrap_or_else(|| self.answer(&f).encode());
                if self.drop_answers > 0 {
                    self.drop_answers -= 1;
                } else {
                    out.extend(r);
                }
            }
        }
        out
    }

    fn answer(&mut self, f: &HostFrame) -> Response {
        let c = f.channel;
        if !f.command {
            if c == 0 {
                return Response::ok(0);
            }
            let chan = &mut self.ch[c as usize];
            if chan.path.is_none() && chan.connecting.is_none() {
                return Self::msg(c, frame::ERROR, "CHANNEL NOT CONNECTED");
            }
            chan.sent.push(f.data.clone());
            return Response::ok(c);
        }
        let text = latin1(&f.data);
        if let Some(r) = self.custom.get(&(c, text.clone())) {
            return r.clone();
        }
        if c == frame::POLL_CHANNEL {
            if text == "G" && self.extended {
                let list: Vec<u8> = (0..=self.channels)
                    .filter(|&n| !self.ch[n as usize].queue.is_empty())
                    .map(|n| n + 1)
                    .collect();
                return Response { channel: c, code: frame::MESSAGE, data: list };
            }
            return Self::msg(c, frame::ERROR, "INVALID CHANNEL NUMBER");
        }
        if c > self.channels {
            return Self::msg(c, frame::ERROR, "INVALID CHANNEL NUMBER");
        }
        if text == "JHOST0" {
            self.hostmode = false;
            return Response::ok(c);
        }
        let upper = text.to_uppercase();
        let rest = text.get(1..).unwrap_or("").trim().to_string();
        let chan = &mut self.ch[c as usize];
        match upper.chars().next().unwrap_or(' ') {
            'G' => {
                // "G0" leaves the link status, "G1" everything else
                let status = |r: &Response| r.code == frame::LINK_STATUS;
                let next = match rest.as_str() {
                    "0" => chan.queue.iter().position(|r| !status(r)),
                    "1" => chan.queue.iter().position(status),
                    _ => Some(0),
                };
                next.and_then(|i| chan.queue.remove(i)).unwrap_or(Response::ok(c))
            }
            'V' => Self::msg(c, frame::MESSAGE, &self.version),
            '#' | '%' => Self::msg(c, frame::ERROR, "INVALID COMMAND"),
            '@' if upper == "@B" => Self::msg(c, frame::MESSAGE, "500"),
            'I' if rest.is_empty() => Self::msg(c, frame::MESSAGE, &chan.my_call.clone()),
            'I' => {
                chan.my_call = rest;
                Response::ok(c)
            }
            'L' if c == 0 => Self::msg(c, frame::MESSAGE, "0 0"),
            'L' => {
                let state = if chan.path.is_some() {
                    4
                } else if chan.connecting.is_some() {
                    1
                } else {
                    0
                };
                let line = format!("0 {} 0 0 0 {state}", chan.queue.len());
                Self::msg(c, frame::MESSAGE, &line)
            }
            'O' => Self::msg(c, frame::MESSAGE, "7"),
            'F' => Self::msg(c, frame::MESSAGE, "40"),
            'C' if rest.is_empty() => match chan.path.as_ref().or(chan.connecting.as_ref()) {
                Some(p) => Self::msg(c, frame::MESSAGE, &p.clone()),
                None if c == 0 => Self::msg(c, frame::MESSAGE, "CQ"),
                None => Self::msg(c, frame::MESSAGE, "CHANNEL NOT CONNECTED"),
            },
            'C' if c == 0 => Response::ok(c),
            'C' => {
                if chan.path.is_some() || chan.connecting.is_some() {
                    Self::msg(c, frame::ERROR, "CHANNEL ALREADY CONNECTED")
                } else if self.busy_calls.contains(&chan.my_call) {
                    Self::msg(c, frame::ERROR, "STATION ALREADY CONNECTED")
                } else {
                    chan.connecting = Some(rest);
                    Response::ok(c)
                }
            }
            'D' => match chan.path.take().or(chan.connecting.take()) {
                Some(p) => {
                    let s = format!("({c}) DISCONNECTED fm {p}");
                    chan.queue.push_back(Self::msg(c, frame::LINK_STATUS, &s));
                    Response::ok(c)
                }
                None => Self::msg(c, frame::ERROR, "CHANNEL NOT CONNECTED"),
            },
            l if l.is_ascii_alphabetic() => Response::ok(c),
            _ => Self::msg(c, frame::ERROR, "INVALID COMMAND"),
        }
    }

    /// The other station answers the connect.
    pub fn answer_connect(&mut self, c: u8) {
        let chan = &mut self.ch[c as usize];
        let p = chan.connecting.take().expect("connecting");
        let p = p.split_once(':').map_or(p.clone(), |(_, b)| b.to_string());
        let s = format!("({c}) CONNECTED to {p}");
        chan.queue.push_back(Self::msg(c, frame::LINK_STATUS, &s));
        chan.path = Some(p);
    }

    /// A station connects to us on channel `c`.
    pub fn incoming(&mut self, c: u8, call: &str) {
        let chan = &mut self.ch[c as usize];
        chan.path = Some(call.to_string());
        let s = format!("({c}) CONNECTED to {call}");
        chan.queue.push_back(Self::msg(c, frame::LINK_STATUS, &s));
    }

    /// The link exists without a message (found by the full check).
    pub fn silent_link(&mut self, c: u8, call: &str) {
        self.ch[c as usize].path = Some(call.to_string());
    }

    pub fn receive(&mut self, c: u8, data: &[u8]) {
        self.ch[c as usize].queue.push_back(Response {
            channel: c,
            code: frame::DATA,
            data: data.to_vec(),
        });
    }

    /// The next "G" on channel `c` is answered with `bytes` as they are.
    pub fn raw(&mut self, c: u8, bytes: &[u8]) {
        self.ch[c as usize].raw.push_back(bytes.to_vec());
    }

    pub fn monitor(&mut self, header: &str, data: Option<&[u8]>) {
        let q = &mut self.ch[0].queue;
        match data {
            Some(d) => {
                q.push_back(Self::msg(0, frame::MONITOR_HEADER_DATA, header));
                q.push_back(Response { channel: 0, code: frame::MONITOR_DATA, data: d.to_vec() });
            }
            None => q.push_back(Self::msg(0, frame::MONITOR_HEADER, header)),
        }
    }

    pub fn my_call(&self, c: u8) -> &str {
        &self.ch[c as usize].my_call
    }

    pub fn sent(&self, c: u8) -> Vec<u8> {
        self.ch[c as usize].sent.concat()
    }

    /// The commands the host gave on channel `c`.
    pub fn commands(&self, c: u8) -> Vec<String> {
        self.log.iter().filter(|f| f.channel == c && f.command).map(|f| latin1(&f.data)).collect()
    }
}

/// The fake as a [`Port`]: answers at once, a read without answer returns at once.
struct FakePort {
    tnc: Arc<Mutex<FakeTnc>>,
    out: VecDeque<u8>,
}

impl Port for FakePort {
    fn write(&mut self, data: &[u8]) -> Result<(), StreamError> {
        let mut tnc = self.tnc.lock().unwrap();
        if tnc.gone {
            return Err(StreamError::Write(std::io::ErrorKind::BrokenPipe.into()));
        }
        if tnc.write_errors > 0 {
            tnc.write_errors -= 1;
            tnc.refused += 1;
            return Err(StreamError::WriteTimeout);
        }
        let r = tnc.input(data);
        drop(tnc);
        self.out.extend(r);
        Ok(())
    }

    fn read(&mut self, _timeout: Duration) -> Result<Vec<u8>, StreamError> {
        let mut tnc = self.tnc.lock().unwrap();
        if tnc.closed {
            return Err(StreamError::Closed);
        }
        if tnc.gone {
            return Err(StreamError::Read(std::io::ErrorKind::BrokenPipe.into()));
        }
        if tnc.read_errors > 0 {
            tnc.read_errors -= 1;
            tnc.failed_reads += 1;
            return Err(StreamError::Read(std::io::Error::other("Gerät nicht bereit")));
        }
        Ok(self.out.drain(..).collect())
    }

    fn purge(&mut self) {
        self.out.clear();
    }
}

fn fast() -> Timeouts {
    Timeouts {
        answer: Duration::from_millis(100),
        resync: Duration::from_millis(20),
        poll: Duration::from_millis(5),
        resync_pause: Duration::from_millis(20),
        reopen: Duration::from_millis(100),
        restore: Duration::from_millis(1500),
    }
}

struct Test {
    tnc: Arc<Mutex<FakeTnc>>,
    events: Receiver<LinkEvent>,
    device: HostmodeDevice,
    seen: Vec<LinkEvent>,
}

fn params() -> HostmodeParams {
    HostmodeParams {
        port: "COM3".into(),
        init: vec!["T 25".into(), "c db0abc".into()],
        deinit: vec!["K 0".into()],
        ..Default::default()
    }
}

fn startup() -> Startup {
    Startup {
        monitor: monitor::ENABLED | monitor::INFORMATION_CONTENT | monitor::LOCAL,
        own_calls: vec![vec!["DL1XYZ".into(), "DL1XYZ-1".into()]],
        restored: Vec::new(),
    }
}

fn start_with(tnc: FakeTnc, startup: Startup) -> Test {
    start_params(tnc, params(), startup)
}

fn start_params(tnc: FakeTnc, params: HostmodeParams, startup: Startup) -> Test {
    let tnc = Arc::new(Mutex::new(tnc));
    let (tx, events) = mpsc::channel();
    let port = FakePort { tnc: Arc::clone(&tnc), out: VecDeque::new() };
    let device = HostmodeDevice::open_port(
        params,
        port,
        startup,
        LinkSink::new(move |e| tx.send(e).is_ok()),
        fast(),
    );
    Test { tnc, events, device, seen: Vec::new() }
}

impl Test {
    /// Waits for the first event `f` accepts.
    fn wait<T>(&mut self, what: &str, f: impl Fn(&LinkEvent) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let e = self
                .events
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no {what}; seen: {:#?}", self.seen));
            let r = f(&e);
            self.seen.push(e);
            if let Some(r) = r {
                return r;
            }
        }
    }

    fn ready(&mut self) -> LinkEvent {
        let info = self.wait("Info", |e| matches!(e, LinkEvent::Info { .. }).then(|| e.clone()));
        self.wait("Ready", |e| match e {
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, .. }) => Some(()),
            _ => None,
        });
        info
    }

    fn tnc(&self) -> std::sync::MutexGuard<'_, FakeTnc> {
        self.tnc.lock().unwrap()
    }

    fn command(&self, c: LinkCommand) {
        assert!(self.device.command(c));
    }

    fn connect(&mut self, request: u32, my_calls: &[&str]) -> Result<(u16, String), ConnectError> {
        self.command(LinkCommand::Connect {
            request,
            port: RadioId::Only,
            path: "DB0ABC".into(),
            my_calls: my_calls.iter().map(|s| s.to_string()).collect(),
            deadline: Instant::now() + Duration::from_secs(8),
        });
        self.wait("ConnectResult", |e| match e {
            LinkEvent::ConnectResult { request: r, result } if *r == request => {
                Some(result.clone())
            }
            _ => None,
        })
    }

    fn closed(&mut self) {
        self.wait("Closed", |e| matches!(e, LinkEvent::Device(DeviceEvent::Closed)).then_some(()));
    }

    /// Waits until the fake has seen `command` on channel `c`.
    fn wait_command(&self, c: u8, command: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.tnc().commands(c).iter().any(|s| s == command) {
            assert!(Instant::now() < deadline, "no {command} on {c}");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn init_tnc2() {
    let mut t = start_with(FakeTnc::new(4), startup());
    let info = t.ready();
    assert_eq!(
        info,
        LinkEvent::Info {
            device_name: "TNC2".into(),
            version: "TNC2 TheFirmware V2.7".into(),
            ports: vec![RadioPort { name: "TNC2".into(), handle: RadioId::Only, id: "HM3".into() }],
            pactor_channel: None,
        }
    );
    assert!(t.seen.contains(&LinkEvent::Device(DeviceEvent::Opened {
        radio_name: "TNC2".into(),
        radio_id: "HM3".into()
    })));
    let init = t.wait("init answers", |e| match e {
        LinkEvent::LocalMonitor { title, text } => Some((title.clone(), text.clone())),
        _ => None,
    });
    assert_eq!(
        init,
        ("[TNC COM3, 38400: Init]".to_string(), "  T 25: ok\r  c db0abc: ignoriert\r".to_string())
    );
    {
        // the own calls in turn on all channels, then the number of channels
        let tnc = t.tnc();
        let calls: Vec<&str> = (0..=4).map(|c| tnc.my_call(c)).collect();
        assert_eq!(calls, ["DL1XYZ", "DL1XYZ", "DL1XYZ-1", "DL1XYZ", "DL1XYZ-1"]);
        let c0 = tnc.commands(0);
        assert!(c0.contains(&"Y4".to_string()), "{c0:?}");
        assert!(c0.contains(&"MIUS".to_string()), "{c0:?}");
        assert!(c0.contains(&"T 25".to_string()));
        assert!(!c0.contains(&"c db0abc".to_string()));
    }

    t.device.close(false);
    t.closed();
    let tnc = t.tnc();
    let c0 = tnc.commands(0);
    assert_eq!(c0[c0.len() - 5..], ["K 0", "MN", "Z3", "S0", "JHOST0"]);
    assert!(!tnc.hostmode);
}

#[test]
fn tnc3_ports_and_extended_hostmode() {
    let mut tnc = FakeTnc::new(4);
    tnc.version = "Turbo-Firmware V1.2".into();
    tnc.extended = true;
    for n in [1, 2] {
        tnc.custom.insert((0, format!("#PORT{n}")), Response::ok(0));
    }
    let mut t = start_with(tnc, startup());
    let LinkEvent::Info { ports, .. } = t.ready() else { unreachable!() };
    let names: Vec<(&str, RadioId, &str)> =
        ports.iter().map(|p| (p.name.as_str(), p.handle, p.id.as_str())).collect();
    assert_eq!(
        names,
        [("TNC3 Port 1", RadioId::Port(1), "HM31"), ("TNC3 Port 2", RadioId::Port(2), "HM32")]
    );
    // a link found by polling "G" on 255
    t.tnc().incoming(2, "DB0XYZ");
    let inc = t.wait("Incoming", |e| match e {
        LinkEvent::Incoming { .. } => Some(e.clone()),
        _ => None,
    });
    assert_eq!(
        inc,
        LinkEvent::Incoming {
            handle: 2,
            path: "DB0XYZ".into(),
            my_call: "DL1XYZ-1".into(),
            connect_text: true,
            radio: None
        }
    );
    t.command(LinkCommand::Accept { handle: 2 });
    t.tnc().receive(2, b"hello\r");
    let data = t.wait("Data", |e| match e {
        LinkEvent::Data { handle: 2, data } => Some(data.clone()),
        _ => None,
    });
    assert_eq!(data, b"hello\r");
}

#[test]
fn ptc_ports() {
    let mut tnc = FakeTnc::new(4);
    tnc.version = "SCS PTC-IIpro".into();
    let c = &mut tnc.custom;
    c.insert((0, "%P9".into()), FakeTnc::msg(0, frame::ERROR, "INVALID VALUE: 3"));
    c.insert((0, "%P1".into()), Response::ok(0));
    c.insert((0, "%P2".into()), Response::ok(0));
    let modem = "Current port settings: SCS - HIGH SPEED MODEM at 9600 baud.\r";
    c.insert((0, "%B".into()), FakeTnc::msg(0, frame::MESSAGE, modem));
    c.insert((1, "%T".into()), Response::ok(1));
    c.insert((2, "%T".into()), FakeTnc::msg(2, frame::MESSAGE, "0"));
    let mut t = start_with(tnc, startup());
    let LinkEvent::Info { ports, pactor_channel, .. } = t.ready() else { unreachable!() };
    assert_eq!(pactor_channel, Some(2));
    let names: Vec<(&str, RadioId)> = ports.iter().map(|p| (p.name.as_str(), p.handle)).collect();
    assert_eq!(
        names,
        [
            ("PTC-II HIGH SPEED MODEM at 9600 baud.", RadioId::Port(1)),
            ("PTC-II HIGH SPEED MODEM at 9600 baud.", RadioId::Port(2)),
            ("PTC-II PACTOR", RadioId::PACTOR)
        ]
    );
    // a Pactor connect goes to the Pactor channel without SSID search
    t.command(LinkCommand::Connect {
        request: 1,
        port: RadioId::PACTOR,
        path: "DL2ABC".into(),
        my_calls: vec!["DL1XYZ".into()],
        deadline: Instant::now() + Duration::from_secs(8),
    });
    let r = t.wait("ConnectResult", |e| match e {
        LinkEvent::ConnectResult { result, .. } => Some(result.clone()),
        _ => None,
    });
    assert_eq!(r, Ok((2, "DL1XYZ".into())));
    assert!(t.tnc().commands(2).contains(&"CDL2ABC".to_string()));
}

/// A modem of SCS as it answers in hostmode when it calls itself a PTC-IIpro, with `ports` ports
/// it takes for "%P", and Pactor on channel 4; `answers` in terminal mode.
fn scs(ports: u8, answers: &[(&str, &str)]) -> FakeTnc {
    let mut tnc = FakeTnc::new(6);
    tnc.version = "PTC-IIpro - Professional Firmware V.4.0".into();
    let c = &mut tnc.custom;
    c.insert((0, "%P9".into()), FakeTnc::msg(0, frame::ERROR, "INVALID VALUE: 9"));
    for n in 1..=ports {
        c.insert((0, format!("%P{n}")), Response::ok(0));
    }
    let modem = "Current port settings: SCS - DSP MULTI MODEM at 9600 baud.";
    c.insert((0, "%B".into()), FakeTnc::msg(0, frame::MESSAGE, modem));
    for ch in 1..4 {
        c.insert((ch, "%T".into()), Response::ok(ch));
    }
    c.insert((4, "%T".into()), FakeTnc::msg(4, frame::MESSAGE, "0"));
    tnc.terminal_answers = answers.iter().map(|(q, a)| (q.to_string(), a.to_string())).collect();
    tnc
}

fn port_list(info: &LinkEvent) -> Vec<(&str, RadioId, &str)> {
    let LinkEvent::Info { ports, .. } = info else { unreachable!() };
    ports.iter().map(|p| (p.name.as_str(), p.handle, p.id.as_str())).collect()
}

/// The modems of the DR series call themselves PTC-IIpro as delivered and take "%P" for more
/// ports than they have: their type in terminal mode counts, and they have two ports.
#[test]
fn dr_modems_have_a_packet_port_and_pactor() {
    let true_type = "#0:U#1:1.00.00#2:1.00#3:N#4:5A0A#5:V";
    let dr9400 = [("V ###", true_type), ("V #", "#0:B#1:4.0#2:2.08#3:N#4:5A0A#5:V")];
    let dr7800 = [("V #", "#0:H#1:1.23#2:1.10#3:N#4:5A0A#5:V")];
    for (answers, name) in [(&dr9400[..], "DR-9400"), (&dr7800[..], "DR-7800")] {
        let mut t = start_with(scs(5, answers), startup());
        let info = t.ready();
        let (packet, pactor) = (format!("{name} Packet"), format!("{name} PACTOR"));
        assert_eq!(
            port_list(&info),
            [(&packet[..], RadioId::Only, "HM31"), (&pactor[..], RadioId::PACTOR, "HM3255")]
        );
        assert!(matches!(info, LinkEvent::Info { pactor_channel: Some(4), .. }));
        assert!(t.tnc().hostmode);
        // no longer as a PTC-IIpro, before the first question
        assert_eq!(
            t.tnc().terminal_lines.iter().find(|l| !l.starts_with("JHOST")).unwrap(),
            "PTCC 0"
        );
        assert!(!t.tnc().commands(0).iter().any(|c| c.starts_with("%P")));
        // packet goes without a port's number, on a channel that is not Pactor's
        assert_eq!(t.connect(1, &["DL1XYZ"]), Ok((6, "DL1XYZ".into())));
        assert!(t.tnc().commands(6).contains(&"CDB0ABC".to_string()));
        // a caller's port is told by the channel
        for (channel, port) in [(4, Some(RadioId::PACTOR)), (2, None)] {
            t.tnc().incoming(channel, "1:DB0XYZ");
            let radio = t.wait("Incoming", |e| match e {
                LinkEvent::Incoming { handle, radio, .. } if *handle == u16::from(channel) => {
                    Some(*radio)
                }
                _ => None,
            });
            assert_eq!(radio, port);
        }
        t.device.close(false);
        t.closed();
    }
}

/// The settings of a PACTOR modem go to it before the init commands: modulation and TX delay to a
/// DR modem only, a PTC may have two packet ports; nothing for a plain hostmode TNC.
#[test]
fn settings_of_a_pactor_modem() {
    let set = |rate: &str, tx_delay| {
        let packet_rate = rate.to_string();
        Some(ScsSettings { packet_rate, tx_delay, listen: false })
    };
    let dr = &[("V ###", "#0:U#1:1.00.00#2:1.00")][..];
    let ptc = &[("V #", "#0:B#1:4.0#2:2.08")][..];
    for (answers, scs, packet, pactor) in [
        (dr, set("R600", 250), &["%B R600", "T 250", "U0"][..], &["%L 0"][..]),
        (dr, set("", 0), &["U0"], &["%L 0"]),
        (ptc, set("R600", 250), &["U0"], &["%L 0"]),
        (dr, None, &["U0"], &[]),
    ] {
        let mut tnc = self::scs(1, answers);
        tnc.custom.insert((0, "%B R600".into()), Response::ok(0));
        tnc.custom.insert((4, "%L 0".into()), Response::ok(4));
        let params = HostmodeParams { scs, ..params() };
        let mut t = start_params(tnc, params, startup());
        t.ready();
        t.wait_command(0, "T 25");
        let with = |c: u8, what: &[&str]| -> Vec<String> {
            let all = t.tnc().commands(c);
            all.into_iter().filter(|s| what.iter().any(|w| s.starts_with(w))).collect()
        };
        assert_eq!(with(0, &["%B ", "T 250", "U0"]), packet);
        assert_eq!(with(4, &["%L"]), pactor);
        t.device.close(false);
        t.closed();
    }
}

/// T1 of a DR modem is in milliseconds.
#[test]
fn frack_of_a_dr_modem() {
    let mut tnc = scs(1, &[("V ###", "#0:U#1:1.00.00#2:1.00")]);
    tnc.custom.insert((6, "F".into()), FakeTnc::msg(6, frame::MESSAGE, "5000"));
    let mut t = start_with(tnc, startup());
    t.ready();
    assert!(t.connect(1, &["DL1XYZ"]).is_ok());
    let frack = t.wait("T1", |e| match e {
        LinkEvent::LinkStatus { handle: 6, status } => status.frack,
        _ => None,
    });
    assert_eq!(frack, 5);
}

/// A PTC keeps the ports it names, whether it answers the question for its type or not; a TNC of
/// another maker is never asked.
#[test]
fn only_the_dr_modems_change() {
    let ports = |t: &mut Test| {
        let info = t.ready();
        port_list(&info).iter().map(|p| p.1).collect::<Vec<_>>()
    };
    let ptc = [RadioId::Port(1), RadioId::Port(2), RadioId::PACTOR];
    for answers in [&[("V #", "#0:B#1:4.0#2:2.08#3:N#4:5A5A")][..], &[("HELP", "")], &[]] {
        let mut t = start_with(scs(2, answers), startup());
        assert_eq!(ports(&mut t), ptc);
        assert_eq!(t.tnc().terminal_lines, ["PTCC 0", "V ###", "V #"]);
    }
    for version in ["TNC2 TheFirmware V2.7", "SCS Tracker DSP TNC"] {
        let mut tnc = FakeTnc::new(4);
        tnc.version = version.into();
        tnc.hostmode = false;
        let mut t = start_with(tnc, startup());
        assert_eq!(ports(&mut t), [RadioId::Only]);
        assert_eq!(t.tnc().terminal_lines, [""; 0], "{version}");
    }
}

/// A connect under the call of another station: once it has ended the channel does not keep the
/// call, nor after one that has failed.
#[test]
fn a_foreign_call_does_not_stay_on_its_channel() {
    let mut tnc = FakeTnc::new(4);
    tnc.busy_calls = vec!["DL1QQQ".into()];
    let mut t = start_with(tnc, startup());
    t.ready();
    assert_eq!(t.connect(1, &["DL1ABC-15"]), Ok((4, "DL1ABC-15".into())));
    t.tnc().answer_connect(4);
    t.wait("Connected", |e| matches!(e, LinkEvent::Connected { handle: 4, .. }).then_some(()));
    assert_eq!(t.tnc().my_call(4), "DL1ABC-15");
    t.command(LinkCommand::Disconnect { handle: 4, level: DiscLevel::End });
    t.wait_command(4, "IDL1XYZ");
    assert_eq!(t.connect(2, &["DL1QQQ"]), Err(ConnectError::NoSsid));
    assert_eq!(t.tnc().my_call(4), "DL1XYZ");
}

/// The data of a link that is held stays in the TNC until it is taken again, or the link ends.
#[test]
fn a_held_link_leaves_its_data_in_the_tnc() {
    let mut t = start_with(FakeTnc::new(4), startup());
    t.ready();
    t.tnc().incoming(3, "2:DB0XYZ");
    let e = t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { .. }).then(|| e.clone()));
    let LinkEvent::Incoming { handle: 3, path, radio, .. } = e else { panic!() };
    assert_eq!((path.as_str(), radio), ("DB0XYZ", Some(RadioId::Port(2))));
    let data = |t: &mut Test| {
        t.wait("Data", |e| match e {
            LinkEvent::Data { data, .. } => Some(data.clone()),
            _ => None,
        })
    };
    t.command(LinkCommand::Hold { handle: 3, on: true });
    t.wait_command(3, "G1");
    t.tnc().receive(3, b"one");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(t.tnc().ch[3].queue.len(), 1);
    t.command(LinkCommand::Hold { handle: 3, on: false });
    assert_eq!(data(&mut t), b"one");
    t.command(LinkCommand::Hold { handle: 3, on: true });
    thread::sleep(Duration::from_millis(50));
    t.tnc().receive(3, b"two");
    t.command(LinkCommand::Disconnect { handle: 3, level: DiscLevel::End });
    assert_eq!(data(&mut t), b"two");
    t.wait("end", |e| matches!(e, LinkEvent::Disconnected { handle: 3, .. }).then_some(()));
}

#[test]
fn outgoing_link() {
    let mut t = start_with(FakeTnc::new(4), startup());
    t.ready();
    // the highest free channel
    assert_eq!(t.connect(7, &["DL1XYZ"]), Ok((4, "DL1XYZ".into())));
    t.command(LinkCommand::Send { handle: 4, data: vec![b'x'; 300] });
    t.tnc().answer_connect(4);
    let path = t.wait("Connected", |e| match e {
        LinkEvent::Connected { handle: 4, path } => Some(path.clone()),
        _ => None,
    });
    assert_eq!(path, "DB0ABC");
    t.wait("link status", |e| match e {
        LinkEvent::LinkStatus { handle: 4, status } if status.state == 4 => Some(()),
        _ => None,
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while t.tnc().sent(4).len() < 300 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(t.tnc().sent(4), vec![b'x'; 300]);

    t.tnc().receive(4, b"hi");
    let d = t.wait("Data", |e| match e {
        LinkEvent::Data { handle: 4, data } => Some(data.clone()),
        _ => None,
    });
    assert_eq!(d, b"hi");

    t.command(LinkCommand::Disconnect { handle: 4, level: DiscLevel::End });
    let d = t.wait("Disconnected", |e| match e {
        LinkEvent::Disconnected { .. } => Some(e.clone()),
        _ => None,
    });
    assert_eq!(
        d,
        LinkEvent::Disconnected { handle: 4, reason: Reason::Normal, path: Some("DB0ABC".into()) }
    );
}

#[test]
fn connect_errors() {
    let mut tnc = FakeTnc::new(2);
    tnc.busy_calls = vec!["DL1XYZ".into()];
    let mut t = start_with(tnc, startup());
    t.ready();
    // the next own call when the station is connected to the first
    assert_eq!(t.connect(1, &["DL1XYZ", "DL1XYZ-1"]), Ok((2, "DL1XYZ-1".into())));
    assert_eq!(t.connect(2, &["DL1XYZ"]), Err(ConnectError::NoSsid));
    t.tnc().silent_link(1, "DB0QQQ");
    assert_eq!(t.connect(3, &["DL1XYZ-2"]), Err(ConnectError::NoFreeChannel));
    t.command(LinkCommand::Connect {
        request: 4,
        port: RadioId::Only,
        path: "DB0ABC".into(),
        my_calls: vec!["DL1XYZ".into()],
        deadline: Instant::now() - Duration::from_secs(1),
    });
    let r = t.wait("timeout", |e| match e {
        LinkEvent::ConnectResult { request: 4, result } => Some(result.clone()),
        _ => None,
    });
    assert_eq!(r, Err(ConnectError::Timeout));
}

#[test]
fn incoming_refused() {
    let mut t = start_with(FakeTnc::new(4), startup());
    t.ready();
    t.tnc().incoming(3, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 3, .. }).then_some(()));
    t.command(LinkCommand::Refuse {
        handle: 3,
        how: Refusal::Busy { text: b"<Paxon>: busy\r".to_vec() },
    });
    t.wait_command(3, "D");
    assert_eq!(t.tnc().sent(3), b"<Paxon>: busy\r");
    // the refused link is not reported again
    t.device.close(false);
    t.closed();
    assert!(!t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Disconnected { handle: 3, .. } | LinkEvent::Connected { .. }
    )));
}

#[test]
fn monitor_frames() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().monitor("1:fm DL1XYZ to CQ ctl UI^ pid F0", Some(b"hello"));
    t.tnc().monitor("fm DL1XYZ to DB0ABC ctl RR2v", None);
    let m = t.wait("Monitor", |e| match e {
        LinkEvent::Monitor(m) => Some(m.clone()),
        _ => None,
    });
    assert_eq!((m.port, m.src.as_str(), m.dest.as_str()), (1, "DL1XYZ", "CQ"));
    assert_eq!((m.kind, m.pid, m.text.as_slice()), (FrameType::Ui, 0xF0, &b"hello"[..]));
    let m = t.wait("Monitor", |e| match e {
        LinkEvent::Monitor(m) => Some(m.clone()),
        _ => None,
    });
    assert_eq!((m.kind, m.rx_seq, m.text.len()), (FrameType::Rr, 2, 0));

    // monitor off: no more frames
    t.command(LinkCommand::Monitor(0));
    t.wait_command(0, "MN");
    t.tnc().monitor("fm DL1XYZ to CQ ctl UI^ pid F0", Some(b"x"));
    t.tnc().silent_link(1, "DB0ABC");
    t.tnc().receive(1, b"-");
    t.wait("Data", |e| matches!(e, LinkEvent::Data { handle: 1, .. }).then_some(()));
    let monitored = t.seen.iter().filter(|e| matches!(e, LinkEvent::Monitor(_))).count();
    assert_eq!(monitored, 2);
}

/// What the monitor settings let through: I frames without their text unless the content is
/// asked for, UI frames only with `UNPROTO`, a header that does not read nothing.
#[test]
fn monitor_settings() {
    let monitored = |t: &mut Test| {
        t.wait("Monitor", |e| match e {
            LinkEvent::Monitor(m) => Some(m.clone()),
            _ => None,
        })
    };
    let startup = Startup { monitor: monitor::STATUS | monitor::INFORMATION, ..startup() };
    let mut t = start_with(FakeTnc::new(2), startup);
    t.ready();
    t.tnc().monitor("fm DL1XYZ to DB0ABC ctl I21^ pid F0", Some(b"text"));
    t.tnc().monitor("fm DL1XYZ to CQ ctl UI^ pid F0", Some(b"unproto"));
    t.tnc().monitor("fm DL1XYZ to", Some(b"broken"));
    t.tnc().monitor("fm DL1XYZ to DB0ABC ctl RR3v", None);
    let m = monitored(&mut t);
    assert_eq!((m.kind, m.rx_seq, m.tx_seq, m.text.len()), (FrameType::I, 2, 1, 0));
    let m = monitored(&mut t);
    assert_eq!((m.kind, m.rx_seq, m.text.len()), (FrameType::Rr, 3, 0));

    t.command(LinkCommand::Monitor(monitor::ENABLED | monitor::INFORMATION_CONTENT));
    t.wait_command(0, "MIUS");
    t.tnc().monitor("fm DL1XYZ to DB0ABC via DB0XYZ* ctl I43+ pid CF", Some(b"text"));
    let m = monitored(&mut t);
    assert_eq!(
        (m.kind, m.digis.as_str(), m.pid, m.text.as_slice()),
        (FrameType::I, "DB0XYZ*", 0xCF, &b"text"[..])
    );
    t.tnc().monitor("fm DL1XYZ to CQ ctl UI- pid F0", Some(b"unproto"));
    let m = monitored(&mut t);
    assert_eq!(
        (m.kind, m.command, m.poll_final, m.text.as_slice()),
        (FrameType::Ui, false, true, &b"unproto"[..])
    );
    t.device.close(false);
    t.closed();
    assert_eq!(t.seen.iter().filter(|e| matches!(e, LinkEvent::Monitor(_))).count(), 4);
}

/// The "I" commands of the own calls, per channel.
fn own_call_commands(tnc: &FakeTnc, channels: u8) -> Vec<Vec<String>> {
    (0..=channels)
        .map(|c| tnc.commands(c).into_iter().filter(|s| s.starts_with('I')).collect())
        .collect()
}

/// The own calls in turn from channel 0, which gets the first one as channel 1 does, until a
/// channel number is invalid; then "Y" with the last channel.
#[test]
fn own_calls_on_all_channels() {
    let mut t = start_with(FakeTnc::new(3), startup());
    t.ready();
    let tnc = t.tnc();
    assert_eq!(
        own_call_commands(&tnc, 4),
        [vec!["IDL1XYZ"], vec!["IDL1XYZ"], vec!["IDL1XYZ-1"], vec!["IDL1XYZ"], vec!["IDL1XYZ-1"],]
    );
    assert!(tnc.commands(0).contains(&"Y3".to_string()));
}

/// A call the TNC refuses on a channel that exists goes to the next channel.
#[test]
fn refused_own_call_goes_to_the_next_channel() {
    let mut tnc = FakeTnc::new(4);
    tnc.custom.insert((2, "IDL1XYZ-1".into()), FakeTnc::msg(2, frame::ERROR, "CALL NOT ALLOWED"));
    let mut t = start_with(tnc, startup());
    t.ready();
    let tnc = t.tnc();
    assert_eq!(
        own_call_commands(&tnc, 5),
        [
            vec!["IDL1XYZ"],
            vec!["IDL1XYZ"],
            vec!["IDL1XYZ-1", "I"],
            vec!["IDL1XYZ-1"],
            vec!["IDL1XYZ"],
            vec!["IDL1XYZ-1"],
        ]
    );
    assert!(tnc.commands(0).contains(&"Y4".to_string()));
}

/// Without own calls the channels are counted with "I" from channel 1; "Y0" leaves the TNC's
/// own number.
#[test]
fn without_own_calls_the_channels_are_counted() {
    let mut t = start_with(FakeTnc::new(3), Startup { own_calls: Vec::new(), ..startup() });
    t.ready();
    let tnc = t.tnc();
    assert_eq!(own_call_commands(&tnc, 4), [vec![], vec!["I"], vec!["I"], vec!["I"], vec!["I"]]);
    assert!(tnc.commands(0).contains(&"Y0".to_string()));
}

/// After a link has come or gone the calls are set again from channel 1, each once.
#[test]
fn own_calls_again_after_a_link() {
    let mut t = start_with(FakeTnc::new(4), startup());
    t.ready();
    t.tnc().log.clear();
    t.tnc().incoming(3, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 3, .. }).then_some(()));
    t.wait_command(2, "IDL1XYZ-1");
    let tnc = t.tnc();
    assert_eq!(
        own_call_commands(&tnc, 4),
        [vec![], vec!["IDL1XYZ"], vec!["IDL1XYZ-1"], vec!["I"], vec![],]
    );
    assert!(!tnc.commands(0).iter().any(|s| s.starts_with('Y')));
}

#[test]
fn resync_after_lost_answer() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().drop_answers = 1;
    let text = t.wait("Ready after resync", |e| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, detail }) => {
            Some(detail.clone())
        }
        _ => None,
    });
    assert_eq!(text, Detail::ErrorCount(1));
    assert!(t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Device(DeviceEvent::Status {
            status: DeviceStatus::Init,
            detail: Detail::Resync(_)
        })
    )));
    // still working
    t.tnc().incoming(1, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 1, .. }).then_some(()));
}

#[test]
fn resync_after_write_errors() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    let seen = t.seen.len();
    // more than two rounds of the resync (264 single bytes, then into hostmode)
    let begun = Instant::now();
    t.tnc().write_errors = 600;
    let text = t.wait("Ready after resync", |e| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, detail }) => {
            Some(detail.clone())
        }
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
            panic!("device failed: {detail}")
        }
        _ => None,
    });
    // one resync, however many of its writes failed
    assert_eq!(text, Detail::ErrorCount(1));
    assert_eq!(t.tnc().refused, 600);
    let starts = t.seen[seen..]
        .iter()
        .filter(|e| {
            matches!(
                e,
                LinkEvent::Device(DeviceEvent::Status {
                    status: DeviceStatus::Init,
                    detail: Detail::Resync(ResyncStep::Start)
                })
            )
        })
        .count();
    assert!(starts >= 3, "{starts} rounds");
    // each round begins with the pause, as in Paxon
    assert!(begun.elapsed() >= fast().resync_pause * 3);
    assert!(t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Device(DeviceEvent::Status {
            status: DeviceStatus::Init,
            detail: Detail::Resync(ResyncStep::Byte(263))
        })
    )));
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Device(DeviceEvent::Closed))));
    // still working
    t.tnc().incoming(1, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 1, .. }).then_some(()));
}

#[test]
fn stops_while_writes_fail() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().write_errors = usize::MAX;
    t.wait("resync", |e| match e {
        LinkEvent::Device(DeviceEvent::Status {
            status: DeviceStatus::Init,
            detail: Detail::Resync(_),
        }) => Some(()),
        _ => None,
    });
    let begun = Instant::now();
    t.device.close(false);
    t.closed();
    assert!(begun.elapsed() < Duration::from_secs(2));
    assert!(!t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, .. })
    )));
}

#[test]
fn resync_after_read_errors() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    let seen = t.seen.len();
    // more than two rounds of the resync
    let begun = Instant::now();
    t.tnc().read_errors = 600;
    let text = t.wait("Ready after resync", |e| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, detail }) => {
            Some(detail.clone())
        }
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
            panic!("device failed: {detail}")
        }
        _ => None,
    });
    assert_eq!(text, Detail::ErrorCount(1));
    assert_eq!(t.tnc().failed_reads, 600);
    let new = &t.seen[seen..];
    let starts = new
        .iter()
        .filter(|e| {
            matches!(
                e,
                LinkEvent::Device(DeviceEvent::Status {
                    status: DeviceStatus::Init,
                    detail: Detail::Resync(ResyncStep::Start)
                })
            )
        })
        .count();
    assert!(starts >= 3, "{starts} rounds");
    assert!(begun.elapsed() >= fast().resync_pause * 3);
    // the error once in the debug log, not for each byte
    let logged = new
        .iter()
        .filter(|e| {
            matches!(e, LinkEvent::Device(DeviceEvent::Debug(t))
                if t == "FEHLER: read: Gerät nicht bereit")
        })
        .count();
    assert_eq!(logged, 1);
    // still working
    t.tnc().incoming(1, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 1, .. }).then_some(()));
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Device(DeviceEvent::Closed))));
}

#[test]
fn stops_while_reads_fail() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().read_errors = usize::MAX;
    t.wait("resync", |e| match e {
        LinkEvent::Device(DeviceEvent::Status {
            status: DeviceStatus::Init,
            detail: Detail::Resync(_),
        }) => Some(()),
        _ => None,
    });
    let begun = Instant::now();
    t.device.close(false);
    t.closed();
    assert!(begun.elapsed() < Duration::from_secs(2));
    assert!(!t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, .. })
    )));
}

#[test]
fn end_of_stream_ends_the_device() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().closed = true;
    t.wait("Error", |e| {
        matches!(e, LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, .. }))
            .then_some(())
    });
    t.closed();
}

impl Test {
    /// Waits for `Ready` after a resync; returns its detail.
    fn ready_again(&mut self) -> Detail {
        self.wait("Ready after resync", |e| match e {
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, detail }) => {
                Some(detail.clone())
            }
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
                panic!("device failed: {detail}")
            }
            _ => None,
        })
    }

    fn logged(&self, text: &str) -> bool {
        self.seen.iter().any(|e| matches!(e, LinkEvent::Device(DeviceEvent::Debug(t)) if t == text))
    }

    /// A station connects on channel `c`: the device reports it.
    fn still_working(&mut self, c: u8) {
        self.tnc().incoming(c, "DB0QQQ");
        let path = self.wait("Incoming", |e| match e {
            LinkEvent::Incoming { handle, path, .. } if *handle == u16::from(c) => {
                Some(path.clone())
            }
            _ => None,
        });
        assert_eq!(path, "DB0QQQ");
    }
}

/// An answer on another channel than the command's (a late answer) is not taken: the device
/// resyncs.
#[test]
fn answer_on_the_wrong_channel_resyncs() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    let wrong = Response {
        channel: 2,
        code: frame::LINK_STATUS,
        data: b"(2) CONNECTED to DB0XYZ".to_vec(),
    };
    t.tnc().raw(1, &wrong.encode());
    assert_eq!(t.ready_again(), Detail::ErrorCount(1));
    assert!(t.logged("FEHLER: Antwort von Kanal 2 statt 1"), "{:#?}", t.seen);
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Incoming { .. })));
    t.still_working(1);
}

/// A text of [`frame::MAX_DATA`] bytes is taken; one byte more is no answer of the TNC: the
/// device resyncs.
#[test]
fn answer_text_longer_than_256_resyncs() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    let status = |c: u8, len: usize| {
        let mut wire = vec![c, frame::LINK_STATUS];
        wire.extend(format!("({c}) CONNECTED to DB0XYZ - ").bytes());
        wire.resize(2 + len, b'x');
        wire.push(0);
        wire
    };
    t.tnc().silent_link(1, "DB0XYZ");
    t.tnc().raw(1, &status(1, frame::MAX_DATA));
    let inc = t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { .. }).then(|| e.clone()));
    assert_eq!(
        inc,
        LinkEvent::Incoming {
            handle: 1,
            path: "DB0XYZ".into(),
            my_call: "DL1XYZ".into(),
            connect_text: true,
            radio: None
        }
    );

    t.tnc().raw(2, &status(2, frame::MAX_DATA + 1));
    assert_eq!(t.ready_again(), Detail::ErrorCount(1));
    assert!(t.logged("FEHLER: Mehr als 256 Bytes gelesen"), "{:#?}", t.seen);
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Incoming { handle: 2, .. })));
}

/// A link status without text is no answer of the TNC: the device resyncs.
#[test]
fn empty_link_status_resyncs() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.tnc().raw(1, &[1, frame::LINK_STATUS, 0]);
    assert_eq!(t.ready_again(), Detail::ErrorCount(1));
    assert!(!t.seen.iter().any(|e| matches!(
        e,
        LinkEvent::Device(DeviceEvent::Debug(text)) if text.starts_with("Verbindungsstatus")
    )));
    t.still_working(1);
}

/// More own calls than the TNC has channels: the calls go onto the channels in turn until a
/// channel number is invalid; the TNC keeps its channels.
#[test]
fn more_own_calls_than_channels() {
    let calls: Vec<String> = (1..=6).map(|n| format!("DL{n}XYZ")).collect();
    let mut t = start_with(FakeTnc::new(2), Startup { own_calls: vec![calls], ..startup() });
    t.ready();
    let tnc = t.tnc();
    let set: Vec<&str> = (0..=2).map(|c| tnc.my_call(c)).collect();
    assert_eq!(set, ["DL1XYZ", "DL1XYZ", "DL2XYZ"]);
    // channel 3 does not exist; no other is tried
    assert_eq!(tnc.commands(3), ["IDL3XYZ"]);
    assert!(tnc.commands(4).is_empty());
    assert!(tnc.commands(0).contains(&"Y2".to_string()), "{:?}", tnc.commands(0));
}

#[test]
fn restored_links_checked() {
    let mut tnc = FakeTnc::new(4);
    tnc.silent_link(1, "DB0ABC via DB0XYZ");
    let mut s = startup();
    s.restored = vec![
        RestoredLink { handle: 1, path: "db0abc v db0xyz".into(), my_call: "DL1XYZ".into() },
        RestoredLink { handle: 2, path: "DB0QQQ".into(), my_call: "DL1XYZ".into() },
    ];
    let mut t = start_with(tnc, s);
    t.ready();
    let d = t.wait("Disconnected", |e| match e {
        LinkEvent::Disconnected { handle, reason, .. } => Some((*handle, *reason)),
        _ => None,
    });
    assert_eq!(d, (2, Reason::LinkFailure));
    t.tnc().receive(1, b"still here");
    t.wait("Data", |e| matches!(e, LinkEvent::Data { handle: 1, .. }).then_some(()));

    // Paxon ends: the link stays up and is not reported
    t.device.close(true);
    t.closed();
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Disconnected { handle: 1, .. })));
    assert!(!t.tnc().commands(1).contains(&"D".to_string()));
}

#[test]
fn disconnect_after_the_data_waits_for_the_data() {
    let mut tnc = FakeTnc::new(4);
    tnc.silent_link(1, "DB0ABC");
    // the TNC has no buffers for now
    tnc.custom.insert((1, "@B".into()), FakeTnc::msg(1, frame::MESSAGE, "100"));
    let mut s = startup();
    s.restored = vec![RestoredLink { handle: 1, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
    let mut t = start_with(tnc, s);
    t.ready();
    t.command(LinkCommand::Send { handle: 1, data: b"bye".to_vec() });
    t.command(LinkCommand::Disconnect { handle: 1, level: DiscLevel::End });
    let deadline = Instant::now() + Duration::from_secs(5);
    while t.tnc().commands(1).iter().filter(|c| *c == "@B").count() < 3 {
        assert!(Instant::now() < deadline, "no rounds");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!t.tnc().commands(1).iter().any(|c| c == "D"), "D waits for the data");
    t.tnc().custom.remove(&(1, "@B".into()));
    t.wait_command(1, "D");
    let tnc = t.tnc();
    let data = tnc.log.iter().position(|f| f.channel == 1 && !f.command).expect("data");
    let d = tnc.log.iter().position(|f| f.channel == 1 && f.command && f.data == b"D").unwrap();
    assert!(data < d, "the data before D");
    assert_eq!(tnc.sent(1), b"bye");
}

#[test]
fn links_kept_at_the_end_get_their_data() {
    let mut tnc = FakeTnc::new(4);
    tnc.silent_link(1, "DB0ABC");
    // the TNC has had no buffers: the data waits in the device thread
    tnc.custom.insert((1, "@B".into()), FakeTnc::msg(1, frame::MESSAGE, "100"));
    let mut s = startup();
    s.restored = vec![RestoredLink { handle: 1, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
    let mut t = start_with(tnc, s);
    t.ready();
    t.command(LinkCommand::Send { handle: 1, data: b"one ".to_vec() });
    t.wait_command(1, "@B");
    // handed over as Paxon ends, not yet taken by the device thread
    t.command(LinkCommand::Send { handle: 1, data: b"two".to_vec() });
    t.device.close(true);
    t.closed();
    assert_eq!(t.tnc().sent(1), b"one two");
    assert!(!t.tnc().commands(1).iter().any(|c| c == "D"), "the link stays");
}

#[test]
fn kill_and_close_disconnect() {
    let mut tnc = FakeTnc::new(4);
    tnc.silent_link(1, "DB0ABC");
    tnc.silent_link(2, "DB0XYZ");
    let mut s = startup();
    s.restored = ["DB0ABC", "DB0XYZ"]
        .iter()
        .zip(1..)
        .map(|(p, h)| RestoredLink { handle: h, path: p.to_string(), my_call: "DL1XYZ".into() })
        .collect();
    let mut t = start_with(tnc, s);
    t.ready();
    t.command(LinkCommand::Disconnect { handle: 1, level: DiscLevel::Kill });
    let d = t.wait("Disconnected", |e| match e {
        LinkEvent::Disconnected { handle, reason, .. } => Some((*handle, *reason)),
        _ => None,
    });
    assert_eq!(d, (1, Reason::Normal));
    t.device.close(false);
    t.closed();
    let d: Vec<_> = t
        .seen
        .iter()
        .filter_map(|e| match e {
            LinkEvent::Disconnected { handle, .. } => Some(*handle),
            _ => None,
        })
        .collect();
    assert_eq!(d, [1, 2]);
    assert!(t.tnc().commands(2).contains(&"D".to_string()));
}

#[test]
fn ui_frame() {
    let mut t = start_with(FakeTnc::new(2), startup());
    t.ready();
    t.command(LinkCommand::SendUi {
        port: RadioId::Port(1),
        dest: "CQ".into(),
        my_call: "DL1XYZ".into(),
        text: b"hello all".to_vec(),
    });
    t.wait_command(0, "C1:CQ");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let tnc = t.tnc();
        if let Some(f) = tnc.log.iter().find(|f| f.channel == 0 && !f.command) {
            assert_eq!(f.data, b"hello all");
            assert!(tnc.commands(0).contains(&"IDL1XYZ".to_string()));
            break;
        }
        assert!(Instant::now() < deadline);
        drop(tnc);
        thread::sleep(Duration::from_millis(5));
    }
}

/// The device over a byte stream, the fake in a thread of its own; the TNC starts in
/// terminal mode.
#[test]
fn over_pipe_from_terminal_mode() {
    let (host_w, mut from_host) = pipe::pipe();
    let (mut to_host, host_r) = pipe::pipe();
    let tnc = Arc::new(Mutex::new(FakeTnc::new(2)));
    tnc.lock().unwrap().hostmode = false;
    let fake = {
        let tnc = Arc::clone(&tnc);
        thread::spawn(move || {
            use std::io::{Read, Write};
            let mut buf = [0u8; 512];
            loop {
                match from_host.read(&mut buf) {
                    Ok(0) => return,
                    Ok(n) => {
                        let out = tnc.lock().unwrap().input(&buf[..n]);
                        if !out.is_empty() && to_host.write_all(&out).is_err() {
                            return;
                        }
                    }
                    Err(_) => {}
                }
            }
        })
    };
    let (tx, events) = mpsc::channel();
    let port = device::LinkPort::new(Link::new(Box::new(host_r), Box::new(host_w)));
    let device = HostmodeDevice::open_port(
        params(),
        port,
        startup(),
        LinkSink::new(move |e| tx.send(e).is_ok()),
        fast(),
    );
    let mut t = Test { tnc, events, device, seen: Vec::new() };
    t.ready();
    assert!(
        t.seen.contains(&LinkEvent::Device(DeviceEvent::Debug("TNC war im Terminalmode.".into())))
    );
    t.tnc().incoming(1, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 1, .. }).then_some(()));
    t.device.close(false);
    t.closed();
    // the fake TNC reads the pipe in its own thread: the deinit may still be on its way
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while t.tnc().hostmode && std::time::Instant::now() < end {
        thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!t.tnc().hostmode);
    drop(t);
    fake.join().unwrap();
}

#[test]
fn port_cannot_open() {
    let (tx, events) = mpsc::channel();
    let mut s = startup();
    s.restored = vec![RestoredLink { handle: 3, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
    let mut device = HostmodeDevice::open(
        HostmodeParams::default(),
        s,
        LinkSink::new(move |e| tx.send(e).is_ok()),
    );
    device.close(false);
    let got: Vec<LinkEvent> = events.try_iter().collect();
    assert_eq!(
        got[1..],
        [
            // the cause in the debug log, the step in the status
            LinkEvent::Device(DeviceEvent::Debug(
                "Schnittstelle nicht geöffnet: no port set".into()
            )),
            LinkEvent::Device(DeviceEvent::Status {
                status: DeviceStatus::Error,
                detail: Detail::OpeningPort
            }),
            LinkEvent::Disconnected { handle: 3, reason: Reason::Normal, path: None },
            LinkEvent::Device(DeviceEvent::Closed),
        ]
    );
}

#[test]
fn stored_lines() {
    let stored = device::encode_lines(&[" T 25 ".into(), "@D 0".into()]);
    assert_eq!(stored, b"T 25\0@D 0\0");
    assert_eq!(device::decode_lines(&stored), ["T 25", "@D 0"]);
    assert!(device::decode_lines(b"no end").is_empty());
    let p = params();
    assert_eq!(p.parameter_text(), "COM3, 38400");
    assert_eq!(HostmodeParams::default().parameter_text(), "-");
    let mut q = p.clone();
    q.init.push("X".into());
    assert!(!p.needs_restart(&q) && p.init_changed(&q));
    q.baudrate = 9600;
    assert!(p.needs_restart(&q));
    q.port = "/dev/ttyUSB0".into();
    assert_eq!(q.device_id(), "/dev/ttyUSB0");
}

/// A device on the fake that opens its port again and again, as a serial port is.
fn start_reopening(tnc: FakeTnc) -> Test {
    start_reopening_with(tnc, startup())
}

fn start_reopening_with(tnc: FakeTnc, startup: Startup) -> Test {
    let tnc = Arc::new(Mutex::new(tnc));
    let (tx, events) = mpsc::channel();
    let open = {
        let tnc = Arc::clone(&tnc);
        move || {
            let mut t = tnc.lock().unwrap();
            if t.gone {
                let source = std::io::ErrorKind::NotFound.into();
                return Err(crate::OpenError::File { port: "COM3".into(), source });
            }
            t.closed = false;
            t.opened += 1;
            Ok(FakePort { tnc: Arc::clone(&tnc), out: VecDeque::new() })
        }
    };
    let device = HostmodeDevice::open_with(
        params(),
        startup,
        LinkSink::new(move |e| tx.send(e).is_ok()),
        fast(),
        open,
    );
    Test { tnc, events, device, seen: Vec::new() }
}

fn is_error(e: &LinkEvent) -> bool {
    matches!(e, LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, .. }))
}

#[test]
fn gone_port_is_reopened() {
    let mut t = start_reopening(FakeTnc::new(2));
    t.ready();
    t.tnc().incoming(1, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 1, .. }).then_some(()));
    t.command(LinkCommand::Accept { handle: 1 });

    // the adapter is pulled: no endless resync, the link is lost, the device waits
    let seen = t.seen.len();
    let begun = Instant::now();
    t.tnc().gone = true;
    t.wait("Disconnected", |e| match e {
        LinkEvent::Disconnected { handle: 1, reason: Reason::LinkFailure, .. } => Some(()),
        _ => None,
    });
    let detail = t.wait("Error", |e| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
            Some(detail.clone())
        }
        _ => None,
    });
    assert!(begun.elapsed() < Duration::from_secs(1));
    assert!(t.seen.len() - seen < 50, "{} events", t.seen.len() - seen);
    // a read or a write notices it first
    let pipe = "broken pipe".to_string();
    let causes = [crate::StreamFault::Write(pipe.clone()), crate::StreamFault::Read(pipe)]
        .map(|f| Detail::Reopening(Box::new(Detail::Stream(f))));
    assert!(causes.contains(&detail), "{detail:?}");
    // tries to open it again, and again
    for _ in 0..2 {
        let detail = t.wait("Error", |e| match e {
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
                Some(detail.clone())
            }
            _ => None,
        });
        assert!(
            matches!(&detail, Detail::Reopening(d) if matches!(**d, Detail::OpenFailed { .. })),
            "{detail:?}"
        );
    }
    // a connect meanwhile fails at once
    assert_eq!(t.connect(7, &["DL1XYZ"]), Err(ConnectError::DeviceError));
    t.command(LinkCommand::Monitor(0));

    // the adapter is back: the TNC is set up again, with the monitor setting of meanwhile
    t.tnc().gone = false;
    t.ready();
    assert_eq!(t.tnc().opened, 2);
    t.wait_command(0, "MN");
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Device(DeviceEvent::Closed))));
    t.tnc().incoming(2, "DB0QQQ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 2, .. }).then_some(()));
    t.device.close(false);
    t.closed();
}

/// The USB adapter comes after the program: the port is opened as soon as it is there, and the
/// links the TNC has kept go on, with what was written to them meanwhile.
#[test]
fn port_missing_at_the_start() {
    let mut tnc = FakeTnc::new(4);
    tnc.silent_link(1, "DB0ABC");
    tnc.gone = true;
    let mut s = startup();
    s.restored = vec![RestoredLink { handle: 1, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
    let mut t = start_reopening_with(tnc, s);
    for _ in 0..2 {
        let detail = t.wait("Error", |e| match e {
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
                Some(detail.clone())
            }
            _ => None,
        });
        assert!(
            matches!(&detail, Detail::Reopening(d) if matches!(**d, Detail::OpenFailed { .. })),
            "{detail:?}"
        );
    }
    assert_eq!(t.connect(7, &["DL1XYZ"]), Err(ConnectError::DeviceError));
    t.command(LinkCommand::Send { handle: 1, data: b"typed\r".to_vec() });
    t.tnc().gone = false;
    t.ready();
    t.tnc().receive(1, b"still here");
    t.wait("Data", |e| matches!(e, LinkEvent::Data { handle: 1, .. }).then_some(()));
    let end = Instant::now() + Duration::from_secs(5);
    while t.tnc().sent(1) != b"typed\r" && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(t.tnc().sent(1), b"typed\r");
    assert!(!t.seen.iter().any(|e| matches!(e, LinkEvent::Disconnected { .. })));
    t.device.close(false);
    t.closed();
}

/// The restored links do not wait for the port for ever, the device does.
#[test]
fn restored_links_give_a_missing_port_up() {
    let mut tnc = FakeTnc::new(4);
    tnc.gone = true;
    let mut s = startup();
    s.restored = vec![RestoredLink { handle: 1, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
    let mut t = start_reopening_with(tnc, s.clone());
    t.wait("Disconnected", |e| {
        matches!(e, LinkEvent::Disconnected { handle: 1, .. }).then_some(())
    });
    t.tnc().gone = false;
    t.ready();
    t.device.close(false);
    t.closed();

    // closed meanwhile: at once
    let mut tnc = FakeTnc::new(4);
    tnc.gone = true;
    let mut t = start_reopening_with(tnc, s);
    t.wait("Error", |e| is_error(e).then_some(()));
    let begun = Instant::now();
    t.device.close(false);
    t.closed();
    assert!(begun.elapsed() < Duration::from_secs(1));
    assert!(t.seen.iter().any(|e| matches!(e, LinkEvent::Disconnected { handle: 1, .. })));
}

#[test]
fn stops_while_reopening() {
    let mut t = start_reopening(FakeTnc::new(2));
    t.ready();
    t.tnc().gone = true;
    t.wait("Error", |e| is_error(e).then_some(()));
    let begun = Instant::now();
    t.device.close(false);
    t.closed();
    assert!(begun.elapsed() < Duration::from_secs(1));
}

/// A modem in the network: its address as the port, the data over Telnet, in which the poll
/// channel 255 goes doubled. The options its server asks for do not disturb the hostmode.
#[test]
fn over_telnet() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().to_string();
    let mut fake = scs(1, &[("V ###", "#0:U#1:1.00.00#2:1.00")]);
    fake.hostmode = false;
    fake.extended = true;
    let tnc = Arc::new(Mutex::new(fake));
    let server = {
        let tnc = Arc::clone(&tnc);
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            // WILL ECHO, DO BINARY
            s.write_all(&[255, 251, 1, 255, 253, 0]).unwrap();
            let mut telnet = crate::telnet::Decoder::default();
            let mut buf = [0u8; 512];
            while let Ok(n @ 1..) = s.read(&mut buf) {
                // (the answers of the decoder are the client's part)
                let mut data = Vec::new();
                telnet.push(&buf[..n], &mut data, &mut Vec::new());
                let out = tnc.lock().unwrap().input(&data);
                let doubled = |&b: &u8| std::iter::repeat_n(b, if b == 255 { 2 } else { 1 });
                let out: Vec<u8> = out.iter().flat_map(doubled).collect();
                if s.write_all(&out).is_err() {
                    return;
                }
            }
        })
    };
    let (tx, events) = mpsc::channel();
    let params = HostmodeParams { port: port.clone(), ..params() };
    assert_eq!(params.parameter_text(), port);
    let device =
        HostmodeDevice::open(params, startup(), LinkSink::new(move |e| tx.send(e).is_ok()));
    let mut t = Test { tnc, events, device, seen: Vec::new() };
    let info = t.ready();
    let id = format!("HM{port}1");
    assert_eq!(port_list(&info)[0], ("DR-9400 Packet", RadioId::Only, id.as_str()));
    assert!(t.seen.contains(&LinkEvent::Device(DeviceEvent::Debug("Extended Hostmode.".into()))));
    t.tnc().incoming(2, "DB0XYZ");
    t.wait("Incoming", |e| matches!(e, LinkEvent::Incoming { handle: 2, .. }).then_some(()));
    t.tnc().receive(2, &[b'a', 255, b'b']);
    let data = t.wait("Data", |e| match e {
        LinkEvent::Data { data, .. } => Some(data.clone()),
        _ => None,
    });
    assert_eq!(data, [b'a', 255, b'b']);
    t.device.close(false);
    t.closed();
    server.join().unwrap();
}
