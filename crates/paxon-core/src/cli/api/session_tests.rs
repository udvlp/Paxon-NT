use super::*;
use paxcore::journal::Journal;
use paxcore::testing::ch;
use paxcore::{ChannelSnapshot, ConnectError, OutputKind, PortSnapshot, RecordedFrame, Station};

const SEC: Duration = Duration::from_secs(1);

/// The settings of a core with two devices.
const SETTINGS: &str = r#"
[[my_calls]]
call = "DL1ABC"
ssids = [0, 7]

[[devices]]
type = "axudp"
name = "Link"
host = "127.0.0.1"
port = 10093

[[devices]]
type = "axudp"
name = "Other"
host = "127.0.0.1"
port = 10094
"#;

/// A session with a core that the test plays.
struct Played {
    s: Session,
    now: Instant,
    journal: Journal,
    snapshot: Snapshot,
    answers: Vec<(Key, Result<Value, String>)>,
    notes: Vec<Value>,
    /// What went to the core, but for questions it answers itself.
    sent: Vec<Command>,
    frames: Vec<RecordedFrame>,
}

impl Played {
    fn new() -> Played {
        let port = |n: u32, status| PortSnapshot {
            port: PortId(n),
            status,
            detail: String::new(),
            info: None,
            radio: None,
        };
        let channel = |n| {
            let info = ChannelInfo { channel: ch(n), ..ChannelInfo::default() };
            ChannelSnapshot { info, ..ChannelSnapshot::default() }
        };
        let mut station = Station::new("DB0XYZ");
        station.name = "Digi Köln".into();
        station.notes = "ask for Ulli".into();
        let key = stationdb::PasswordKey::new(
            "DL1ABC",
            stationdb::PasswordKind::ALL[0],
            stationdb::PasswordMethod::ALL[0],
        );
        station.passwords.push(stationdb::Password { key, value: "password4711".into() });
        let snapshot = Snapshot {
            ports: vec![port(0, DeviceStatus::Ready), port(1, DeviceStatus::Error)],
            channels: vec![channel(1), channel(2)],
            stations: Some(vec![station]),
            ..Snapshot::default()
        };
        let mut p = Played {
            s: Session::new(None, 50 * SEC),
            now: Instant::now(),
            journal: Journal::new(1000),
            snapshot,
            answers: Vec::new(),
            notes: Vec::new(),
            sent: Vec::new(),
            frames: Vec::new(),
        };
        p.s.joined("Paxon NT 4".into());
        p.run();
        p
    }

    /// Answers what the session asks.
    fn run(&mut self) {
        loop {
            let out = self.s.take_out();
            if out.is_empty() {
                return;
            }
            for o in out {
                match o {
                    Out::Answer { key, result } => self.answers.push((key, result)),
                    Out::Note(n) => self.notes.push(n),
                    Out::Core { command, .. } => {
                        if let Some(e) = self.reply(&command) {
                            self.s.event(&e, self.now);
                        } else {
                            self.sent.push(*command);
                        }
                    }
                }
            }
        }
    }

    fn reply(&self, command: &Command) -> Option<Event> {
        Some(match command {
            Command::CoreSettings { request } => Event::CoreSettings {
                request: *request,
                settings: SETTINGS.into(),
                device_numbers: None,
                folders: None,
            },
            Command::Snapshot { request } => {
                Event::Snapshot { request: *request, snapshot: Box::new(self.snapshot.clone()) }
            }
            Command::JournalPage { request, channel, before, count } => Event::JournalPage {
                request: *request,
                channel: *channel,
                lines: self.journal.page(*before, *count),
            },
            Command::Frames { request, .. } => Event::Frames {
                request: *request,
                last: self.frames.len() as u32,
                frames: self.frames.clone(),
            },
            _ => return None,
        })
    }

    fn event(&mut self, e: Event) {
        self.s.event(&e, self.now);
        self.run();
    }

    fn call(&mut self, name: &str, args: Value) {
        let Value::Object(args) = args else { panic!() };
        self.s.call(1, name, args, self.now);
        self.run();
    }

    /// The answer to a call that has one at once.
    fn said(&mut self, name: &str, args: Value) -> Result<Value, String> {
        self.call(name, args);
        self.answer().unwrap_or_else(|| panic!("{name}: no answer"))
    }

    fn answer(&mut self) -> Option<Result<Value, String>> {
        assert!(self.answers.len() < 2, "{:?}", self.answers);
        self.answers.pop().map(|(_, r)| r)
    }

    /// Lets the time go by, as the loop does.
    fn pass(&mut self, d: Duration) {
        let end = self.now + d;
        while let Some(t) = self.s.next().filter(|t| *t <= end) {
            self.now = self.now.max(t);
            self.s.time(self.now);
            self.run();
        }
        self.now = end;
    }

    fn status(&mut self, n: u8, status: ConnStatus) {
        let info = ChannelInfo {
            channel: ch(n),
            status,
            call: "DB0XYZ".into(),
            my_call: "DL1ABC".into(),
            ..ChannelInfo::default()
        };
        self.snapshot.channels[usize::from(n) - 1].info = info.clone();
        self.event(Event::Channel { info });
    }

    fn write(&mut self, kind: OutputKind, text: &str) {
        self.journal.write(kind, text, 1000);
        self.event(Event::Output { channel: Console::Channel(ch(1)), kind, text: text.into() });
    }

    /// Channel 1 is connected, its status line written.
    fn up(&mut self) {
        self.journal.mark(LineMark::Connected);
        self.write(OutputKind::Status, "*** connected\n");
        self.status(1, ConnStatus::Connected);
        self.event(Event::Connected { channel: ch(1), outgoing: true });
    }

    /// The request of the last command.
    fn request(&self) -> RequestId {
        match self.sent.last() {
            Some(Command::Connect { request, .. } | Command::Ping { request, .. }) => *request,
            c => panic!("{c:?}"),
        }
    }

    fn connect_result(&mut self, result: Result<(), ConnectError>) {
        let request = self.request();
        let channel = result.is_ok().then_some(ch(1));
        self.event(Event::ConnectResult { request, channel, result });
    }
}

#[test]
fn the_station_is_told() {
    let mut p = Played::new();
    let v = p.said("status", json!({})).unwrap();
    assert_eq!(v["my_calls"], json!(["DL1ABC", "DL1ABC-7"]));
    assert_eq!(
        (&v["ports"][0]["name"], &v["ports"][0]["state"]),
        (&"AXUDP10093 Link".into(), &"ready".into())
    );
    assert_eq!(v["ports"][1]["state"], "error");
    assert_eq!(v["paxnet"], Value::Null);
    let v = p.said("stations", json!({ "search": "köln" })).unwrap();
    assert_eq!(v["stations"][0]["notes"], "ask for Ulli");
    assert!(!v.to_string().contains("password"), "{v}");
    assert_eq!(p.said("stations", json!({ "search": "berlin" })).unwrap()["found"], 0);
    assert_eq!(p.said("channels", json!({})).unwrap()["channels"], json!([]));
}

#[test]
fn a_connection_is_set_up_used_and_ended() {
    let mut p = Played::new();
    p.call("connect", json!({ "call": "db0xyz via db0abc" }));
    // (the one port that is ready, the first own call)
    let Some(Command::Connect { port, my_call, path, .. }) = p.sent.last() else { panic!() };
    assert_eq!(
        (*port, my_call.as_str(), path.as_str()),
        (PortId(0), "DL1ABC", "DB0XYZ VIA DB0ABC")
    );
    p.connect_result(Ok(()));
    p.status(1, ConnStatus::Connecting);
    assert!(p.answer().is_none());
    p.up();
    p.write(OutputKind::Received, "Hello\n=>");
    let v = p.answer().unwrap().unwrap();
    assert_eq!((&v["channel"], &v["state"]), (&1.into(), &"connected".into()));

    // what it says first
    let v = p.said("read", json!({ "channel": 1, "after": v["next"], "until": "=>", "wait": 9 }));
    let v = v.unwrap();
    assert_eq!((&v["text"][0]["text"], &v["ended"]), (&"Hello\n=>".into(), &"until".into()));

    // a command and its answer up to the prompt
    let send = json!({ "channel": 1, "text": "U", "until": "=>", "wait": 9 });
    p.call("send", send);
    let sent = Command::SendCommand { channel: ch(1), text: "U\n".into() };
    assert_eq!(p.sent.last(), Some(&sent));
    p.write(OutputKind::Sent, "U\n");
    p.write(OutputKind::Received, "nobody\n");
    p.pass(SEC);
    assert!(p.answer().is_none());
    p.write(OutputKind::Received, "=>");
    p.pass(SEC);
    let v = p.answer().unwrap().unwrap();
    assert_eq!(v["text"][0]["text"], "U\n");
    assert_eq!(v["text"][1]["text"], "nobody\n=>");

    p.call("disconnect", json!({ "channel": 1 }));
    assert_eq!(p.sent.last(), Some(&Command::Disconnect { channel: ch(1) }));
    p.status(1, ConnStatus::Disconnected);
    p.event(Event::Disconnected { channel: ch(1), reason: DisconnectReason::Normal });
    assert_eq!(p.answer().unwrap().unwrap()["state"], "disconnected");
    assert!(p.said("disconnect", json!({ "channel": 1 })).is_err());
    assert!(p.said("send", json!({ "channel": 1, "text": "x" })).unwrap_err().contains("not conn"));
}

#[test]
fn a_connect_that_fails_says_why() {
    let mut p = Played::new();
    p.call("connect", json!({ "call": "DB0XYZ" }));
    p.connect_result(Err(ConnectError::NoFreeChannel));
    assert!(p.answer().unwrap().unwrap_err().contains("no free channel"));
    p.call("connect", json!({ "call": "DB0XYZ" }));
    p.connect_result(Ok(()));
    p.event(Event::Disconnected { channel: ch(1), reason: DisconnectReason::Busy });
    assert!(p.answer().unwrap().unwrap_err().contains("busy"));
    // it is told that it is over before the answer
    p.call("connect", json!({ "call": "DB0XYZ" }));
    p.event(Event::Disconnected { channel: ch(1), reason: DisconnectReason::LinkFailure });
    p.connect_result(Ok(()));
    assert!(p.answer().unwrap().unwrap_err().contains("link failure"));
    // it takes long
    p.call("connect", json!({ "call": "DB0XYZ", "wait": 5 }));
    p.connect_result(Ok(()));
    p.status(1, ConnStatus::Connecting);
    p.pass(6 * SEC);
    assert_eq!(p.answer().unwrap().unwrap()["state"], "connecting");
    for (args, why) in [
        (json!({ "call": "NO CALLSIGN AT ALL" }), "no callsign"),
        (json!({ "call": "DB0XYZ", "my_call": "DL9XYZ" }), "no own callsign"),
        (json!({ "call": "DB0XYZ", "my_call": "DL1ABC-7", "port": "nowhere" }), "no port"),
        (json!({ "call": "DB0XYZ", "port": "paxnet" }), "PaxNet does not run"),
        (json!({ "call": "DB0XYZ", "radio": "9" }), "no radio channel"),
    ] {
        let e = p.said("connect", args).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    // of two ports that are ready one has to be named
    p.snapshot.ports[1].status = DeviceStatus::Ready;
    assert!(p.said("connect", json!({ "call": "DB0XYZ" })).unwrap_err().contains("which port"));
}

#[test]
fn text_is_waited_for_until_it_is_quiet_or_the_time_is_over() {
    let mut p = Played::new();
    p.up();
    p.write(OutputKind::Received, "old\n");
    // the last lines at once
    let v = p.said("read", json!({ "channel": 1, "lines": 1 })).unwrap();
    assert_eq!((v["text"].as_array().unwrap().len(), v.get("ended")), (1, None));
    let next = v["next"].clone();
    let read = json!({ "channel": 1, "after": next, "wait": 20 });
    p.call("read", read.clone());
    p.pass(8 * SEC);
    assert!(p.answer().is_none());
    p.write(OutputKind::Received, "new\n");
    p.pass(3 * SEC);
    p.write(OutputKind::Received, "more\n");
    p.pass(3 * SEC);
    assert!(p.answer().is_none());
    p.pass(3 * SEC);
    let v = p.answer().unwrap().unwrap();
    assert_eq!((&v["text"][0]["text"], &v["ended"]), (&"new\nmore\n".into(), &"quiet".into()));
    // nothing comes
    let read = json!({ "channel": 1, "after": v["next"], "wait": 20 });
    p.call("read", read.clone());
    p.pass(21 * SEC);
    let w = p.answer().unwrap().unwrap();
    assert_eq!((&w["ended"], &w["next"]), (&"time".into(), &v["next"]));
    // the connection ends meanwhile
    p.call("read", read);
    p.write(OutputKind::Status, "*** disconnected\n");
    p.status(1, ConnStatus::Disconnected);
    p.event(Event::Disconnected { channel: ch(1), reason: DisconnectReason::Normal });
    p.pass(SEC);
    let v = p.answer().unwrap().unwrap();
    assert_eq!((&v["ended"], &v["text"][0]["kind"]), (&"disconnected".into(), &"status".into()));
}

#[test]
fn long_text_and_a_place_that_is_gone() {
    let mut p = Played::new();
    p.up();
    for n in 0..30 {
        p.write(OutputKind::Received, &format!("{n}\n"));
    }
    let v = p.said("read", json!({ "channel": 1, "after": "5.0", "lines": 3, "wait": 9 })).unwrap();
    assert_eq!((&v["text"][0]["text"], &v["ended"]), (&"4\n5\n6\n".into(), &"lines".into()));
    assert_eq!(v["next"], "8.0");
    let gone = p.said("read", json!({ "channel": 1, "after": "900.0" }));
    assert!(gone.unwrap_err().contains("started over"));
    assert!(p.said("read", json!({ "channel": 9 })).unwrap_err().contains("no channel 9"));
}

#[test]
fn calls_do_not_go_round_in_circles() {
    let mut p = Played::new();
    for _ in 0..CALLS {
        p.call("ping", json!({ "call": "DB0XYZ" }));
        let request = p.request();
        p.event(Event::PingResult { request, ms: Some(340), error: None });
        assert_eq!(p.answer().unwrap().unwrap()["ms"], 340);
    }
    let sent = p.sent.len();
    assert!(p.said("connect", json!({ "call": "DB0XYZ" })).unwrap_err().contains("try again in"));
    assert_eq!(p.sent.len(), sent);
    p.pass(61 * SEC);
    p.call("connect", json!({ "call": "DB0XYZ" }));
    assert_eq!(p.sent.len(), sent + 1);
}

#[test]
fn several_calls_wait_at_a_time_and_the_core_goes() {
    let mut p = Played::new();
    p.up();
    p.s.notes = true;
    p.call("read", json!({ "channel": 1, "after": "1.0", "wait": 30 }));
    let v = {
        p.s.call(2, "status", Map::new(), p.now);
        p.run();
        p.answers.remove(0)
    };
    assert_eq!(v.0, 2);
    p.write(OutputKind::Received, "a\u{7}b");
    assert_eq!(p.notes.last().unwrap()["text"], "ab");
    p.s.lost("gone");
    p.run();
    assert_eq!(p.answer(), Some(Err("gone".into())));
    assert!(!p.s.connected() && !p.s.busy());
    // a core that says nothing
    p.s.joined(String::new());
    p.s.take_out();
    p.s.call(3, "status", Map::new(), p.now);
    p.pass(11 * SEC);
    assert_eq!(p.answer(), Some(Err("the core does not answer".into())));
}

#[test]
fn frames_are_waited_for() {
    let mut p = Played::new();
    p.call("monitor", json!({ "wait": 10, "port": "Link" }));
    p.pass(3 * SEC);
    assert!(p.answer().is_none());
    let f = ax25::Frame {
        src: ax25::Callsign::parse("DB0XYZ").unwrap(),
        dest: ax25::Callsign::parse("DL1ABC").unwrap(),
        control: ax25::Control::U(ax25::Unnumbered::Ui),
        pid: ax25::PID_TEXT,
        ..Default::default()
    };
    let data = f.encode();
    p.frames.push(RecordedFrame { port: PortId(0), radio: 0, sent: false, at: 0, data });
    p.pass(2 * SEC);
    let v = p.answer().unwrap().unwrap();
    assert_eq!((&v["frames"][0]["from"], &v["next"]), (&"DB0XYZ".into(), &"1".into()));
    p.call("monitor", json!({ "wait": 4, "calls": "DL9*" }));
    p.pass(5 * SEC);
    assert_eq!(p.answer().unwrap().unwrap()["frames"], json!([]));
}
