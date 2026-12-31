//! Links between two of the extension `examples/plain_modem.rs`, each a program of its own, and
//! what happens when an extension does not do what it should.

use std::io::Write;
use std::sync::mpsc;

use paxon_addon::Description;
use soundcard::SoundError;

use super::*;
use crate::air::Place;
use crate::link::LinkMessage;

/// The sound card of a transceiver in the tests: what is played goes to `air`.
#[derive(Default)]
struct Radio {
    heard: VecDeque<Vec<f32>>,
    air: VecDeque<f32>,
    gone: bool,
}

impl Sound for Radio {
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, String> {
        if self.gone {
            return Err("unplugged".into());
        }
        let block = self.heard.pop_front();
        if block.is_none() {
            std::thread::sleep(timeout.min(Duration::from_millis(5)));
        }
        Ok(block)
    }

    fn send(&mut self, samples: &[f32]) -> Result<(), String> {
        assert!(self.air.is_empty() || samples.len() < 9600, "one transmission at a time");
        self.air.extend(samples);
        Ok(())
    }

    fn sends(&self) -> bool {
        !self.air.is_empty()
    }
}

/// The program of the example; `cargo test` builds it beside the tests.
fn example() -> PathBuf {
    let own = std::env::current_exe().unwrap();
    let name = format!("examples/plain_modem{}", std::env::consts::EXE_SUFFIX);
    // (how deep the tests lie depends on the version of cargo)
    let path = own.ancestors().skip(1).map(|p| p.join(&name)).find(|p| p.is_file());
    path.expect("cargo build -p devices --example plain_modem")
}

fn params(speed: &str) -> AddonParams {
    let text = include_str!("../../examples/plain_modem.toml");
    let d = Description::parse(text).expect("plain_modem.toml");
    let chosen = [("speed".to_string(), speed.to_string())].into();
    let settings = d.values(&chosen);
    AddonParams {
        program: Ok(example()),
        name: d.name.clone(),
        radio: d.chosen(&settings).radio,
        settings,
        sound: SoundParams { input: "USB".into(), ..SoundParams::default() },
        level: 50,
    }
}

fn startup(call: &str) -> Startup {
    Startup {
        monitor: monitor::STATUS | monitor::INFORMATION | monitor::UNPROTO | monitor::LOCAL,
        own_calls: vec![vec![call.to_string()]],
        restored: Vec::new(),
    }
}

/// Two devices with a program each, and their transceivers on the same frequency.
struct Pair {
    bridges: [Bridge; 2],
    radios: [Radio; 2],
    events: [Receiver<LinkMessage>; 2],
    seen: [Vec<LinkEvent>; 2],
}

/// A step of the time: 10 ms.
const BLOCK: usize = 480;

impl Pair {
    fn new() -> Pair {
        let bridge = |call: &str, device| {
            let (tx, rx) = mpsc::channel();
            let air = Air::join_in(&Default::default(), Place::default());
            let params = params("1200");
            let process = Process::start(&example()).unwrap();
            let mut b = Bridge::new(params, &startup(call), LinkSink::channel(device, tx), air);
            // the time of the test waits for the programs
            b.answer = HANGS;
            b.greet(process, &StopFlags::default()).unwrap();
            b.opened(&Radio::default());
            (b, rx)
        };
        let ((a, ra), (b, rb)) = (bridge("DL1XYZ", 0), bridge("DB0ABC", 1));
        let (radios, seen) = Default::default();
        Pair { bridges: [a, b], radios, events: [ra, rb], seen }
    }

    fn step(&mut self) {
        let sent: Vec<Vec<f32>> = (self.radios.iter_mut())
            .map(|r| (0..BLOCK).map(|_| r.air.pop_front().unwrap_or(0.0)).collect())
            .collect();
        for i in 0..2 {
            self.radios[i].heard.push_back(sent[1 - i].clone());
            let step = self.bridges[i].step(&mut self.radios[i], Duration::ZERO);
            assert!(step.is_ok());
            self.seen[i].extend(self.events[i].try_iter().map(|m| m.event));
        }
    }

    /// Lets time pass until `done` gives something for the events of side `i`, which are gone
    /// then.
    fn wait<T>(&mut self, i: usize, what: &str, done: impl Fn(&LinkEvent) -> Option<T>) -> T {
        for _ in 0..6_000 {
            let found = self.seen[i].iter().enumerate().find_map(|(at, e)| Some((at, done(e)?)));
            if let Some((at, t)) = found {
                self.seen[i].drain(..=at);
                return t;
            }
            self.step();
        }
        panic!("{what}: {:?}", self.seen[i]);
    }

    fn connect(&mut self) -> [u16; 2] {
        self.bridges[0].command(call(7, "DB0ABC"));
        let a = self.wait(0, "result", connected).expect("a link");
        let b = self.wait(1, "incoming", |e| match e {
            LinkEvent::Incoming { handle, path, my_call, connect_text: true, radio } => {
                assert_eq!((path.as_str(), my_call.as_str()), ("DL1XYZ", "DB0ABC"));
                assert_eq!(*radio, Some(RadioId::Only));
                Some(*handle)
            }
            _ => None,
        });
        self.bridges[1].command(LinkCommand::Accept { handle: b });
        let up = |e: &LinkEvent| matches!(e, LinkEvent::Connected { .. }).then_some(());
        self.wait(0, "connected", up);
        [a, b]
    }

    fn data(&mut self, i: usize, len: usize) -> Vec<u8> {
        let mut all = Vec::new();
        while all.len() < len {
            all.extend(self.wait(i, "data", |e| match e {
                LinkEvent::Data { data, .. } => Some(data.clone()),
                _ => None,
            }));
        }
        all
    }

    fn ended(&mut self, i: usize) -> (u16, Reason) {
        self.wait(i, "end", ended)
    }
}

fn call(request: u32, path: &str) -> LinkCommand {
    LinkCommand::Connect {
        request,
        port: RadioId::Only,
        path: path.into(),
        my_calls: vec!["DL1XYZ".into()],
        deadline: Instant::now() + Duration::from_secs(8),
    }
}

/// The result of the request 7.
fn connected(e: &LinkEvent) -> Option<Result<u16, ConnectError>> {
    let LinkEvent::ConnectResult { request: 7, result } = e else { return None };
    Some(result.clone().map(|(handle, my_call)| {
        assert_eq!(my_call, "DL1XYZ");
        handle
    }))
}

fn ended(e: &LinkEvent) -> Option<(u16, Reason)> {
    let LinkEvent::Disconnected { handle, reason, .. } = e else { return None };
    Some((*handle, *reason))
}

#[test]
fn a_link_between_two_programs() {
    let mut p = Pair::new();
    let [a, b] = p.connect();
    let text: Vec<u8> = (0..700u32).map(|i| (i * i / 7) as u8).collect();
    p.bridges[0].command(LinkCommand::Send { handle: a, data: text.clone() });
    p.wait(0, "queued", |e| match e {
        LinkEvent::LinkStatus { status, .. } => (status.unack == 3).then_some(()),
        _ => None,
    });
    assert_eq!(p.data(1, text.len()), text);
    p.wait(0, "acknowledged", |e| match e {
        LinkEvent::LinkStatus { status, .. } => (status.unack == 0).then_some(()),
        _ => None,
    });
    p.bridges[1].command(LinkCommand::Send { handle: b, data: b"Bye\r".to_vec() });
    p.bridges[1].command(LinkCommand::Disconnect { handle: b, level: DiscLevel::End });
    assert_eq!(p.data(0, 4), b"Bye\r");
    assert_eq!((p.ended(0), p.ended(1)), ((a, Reason::Normal), (b, Reason::Normal)));
    assert!(p.bridges.iter().all(|b| b.links.is_empty()));

    // a station that is not there
    p.bridges[0].command(call(7, "DB0NIL"));
    let handle = p.wait(0, "result", connected).unwrap();
    p.bridges[0].command(call(7, "DB0ABC"));
    assert_eq!(p.wait(0, "result", connected), Err(ConnectError::NoFreeChannel));
    assert_eq!(p.ended(0), (handle, Reason::LinkFailure));
}

#[test]
fn a_ui_frame_is_heard() {
    let mut p = Pair::new();
    p.bridges[0].command(LinkCommand::SendUi {
        port: RadioId::Only,
        dest: "BEACON".into(),
        my_call: "DL1XYZ-7".into(),
        text: b"Paxon\r".to_vec(),
    });
    for (i, sent) in [(0, true), (1, false)] {
        let frame = p.wait(i, "UI frame", |e| match e {
            LinkEvent::Monitor(f) => Some(f.clone()),
            _ => None,
        });
        let wanted = MonitorFrame {
            src: "DL1XYZ-7".into(),
            dest: "BEACON".into(),
            command: true,
            sent,
            text: b"Paxon\r".to_vec(),
            ..Default::default()
        };
        assert_eq!(frame, wanted);
    }
}

/// The tone is as strong as the level says, and ends when it is told to; a call waits for it.
#[test]
fn a_tone_to_set_the_level() {
    let mut p = Pair::new();
    p.step();
    p.bridges[0].command(LinkCommand::TestSignal(60));
    p.step();
    p.step();
    let peak = p.radios[0].air.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!((peak - 0.5).abs() < 0.01, "{peak}");
    p.bridges[0].command(LinkCommand::TestSignal(0));
    p.bridges[0].command(call(7, "DB0ABC"));
    for _ in 1..p.radios[0].air.len() / BLOCK {
        p.step();
        assert!(p.bridges[0].tone_until.is_some() && p.bridges[0].ready.is_none());
    }
    p.wait(1, "incoming", |e| matches!(e, LinkEvent::Incoming { .. }).then_some(()));
}

/// While another modem on the transceiver hears somebody or sends, nothing goes out.
#[test]
fn a_call_waits_for_the_other_modem() {
    let stations = Default::default();
    let mut p = Pair::new();
    p.bridges[0].air = Air::join_in(&stations, Place::default());
    let other = Air::join_in(&stations, Place::default());
    other.set_dcd(true);
    p.step();
    p.bridges[0].command(call(7, "DB0ABC"));
    for _ in 0..50 {
        p.step();
    }
    assert!(p.radios[0].air.is_empty());
    other.set_dcd(false);
    let now = Instant::now();
    assert!(other.send(now, now + Duration::from_millis(100)));
    p.step();
    assert!(p.radios[0].air.is_empty());
    p.wait(1, "incoming", |e| matches!(e, LinkEvent::Incoming { .. }).then_some(()));
    assert!(now.elapsed() >= Duration::from_millis(100));
}

/// A device with a program played by `play`, which gets what the device says and how to answer.
struct Played {
    device: AddonDevice,
    events: Receiver<LinkMessage>,
}

type Answers = Box<dyn Write + Send>;

impl Played {
    fn new(
        play: impl Fn(u32, &mut dyn std::io::Read, Answers) + Send + Sync + 'static,
        card: impl FnMut() -> Result<Radio, OpenError> + Send + 'static,
    ) -> Played {
        let (tx, events) = mpsc::channel();
        let play = Arc::new(play);
        let mut started = 0;
        let start = move || {
            started += 1;
            let (from, answers) = std::io::pipe().unwrap();
            let (mut questions, to) = std::io::pipe().unwrap();
            let (play, n) = (Arc::clone(&play), started);
            std::thread::spawn(move || play(n, &mut questions, Box::new(answers)));
            Ok(Process::played(from, to))
        };
        let device = AddonDevice::open_with(
            params("1200"),
            startup("DL1XYZ"),
            LinkSink::channel(0, tx),
            Air::join_in(&Default::default(), Place::default()),
            Duration::from_millis(20),
            start,
            card,
        );
        Played { device, events }
    }

    fn wait<T>(&self, what: &str, done: impl Fn(&LinkEvent) -> Option<T>) -> T {
        loop {
            let e = self.events.recv_timeout(Duration::from_secs(5)).expect(what).event;
            if let Some(t) = done(&e) {
                return t;
            }
        }
    }

    fn ready(&self) {
        self.wait("ready", |e| {
            let LinkEvent::Device(DeviceEvent::Status { status, .. }) = e else { return None };
            (*status == DeviceStatus::Ready).then_some(())
        });
    }

    /// Why the device does not work.
    fn error(&self) -> String {
        self.wait("an error", |e| {
            let LinkEvent::Device(DeviceEvent::Status { detail, .. }) = e else { return None };
            let Detail::Reopening(cause) = detail else { return None };
            let Detail::OpenFailed { port, error } = &**cause else { panic!("{cause:?}") };
            Some(format!("{port}: {error}"))
        })
    }
}

fn say(answers: &mut Answers, message: FromAddon) {
    let _ = Unit::Message(message).write(answers);
}

fn hello(answers: &mut Answers) {
    say(answers, FromAddon::Hello { version: VERSION, text: "played".into(), error: None });
}

/// Hands every message to `message` until the device closes the pipe.
fn listen(from: &mut dyn std::io::Read, mut message: impl FnMut(ToAddon)) {
    let mut from = from;
    while let Ok(Some(unit)) = Unit::read(&mut from) {
        if let Unit::Message(m) = unit {
            message(m);
        }
    }
}

/// A program that ends takes its link and the requests with it and is started again.
#[test]
fn a_program_that_ends_is_started_again() {
    let play = |n, from: &mut dyn std::io::Read, mut answers: Answers| {
        hello(&mut answers);
        listen(from, |m| match m {
            ToAddon::Connect { request, .. } if n == 1 => {
                let (handle, busy) = (Some(5), false);
                say(&mut answers, FromAddon::ConnectResult { request, handle, busy });
            }
            // (another program would be ended by the system here)
            ToAddon::Ping { .. } => {
                say(&mut answers, FromAddon::Hello { version: 0, text: String::new(), error: None })
            }
            ToAddon::View { .. } => answers = Box::new(std::io::sink()),
            _ => {}
        });
    };
    let p = Played::new(play, || Ok(Radio::default()));
    p.ready();
    p.device.command(call(7, "DB0ABC"));
    assert_eq!(p.wait("result", connected), Ok(5));
    p.device.command(LinkCommand::Ping {
        request: 8,
        my_call: "DL1XYZ".into(),
        path: "DB0ABC".into(),
        deadline: Instant::now() + Duration::from_secs(8),
    });
    p.device.command(LinkCommand::View { request: 9 });
    assert_eq!(p.wait("end", ended), (5, Reason::LinkFailure));
    let pinged = |e: &LinkEvent| match e {
        LinkEvent::Pinged { request: 8, result } => Some(*result),
        _ => None,
    };
    assert_eq!(p.wait("ping", pinged), Err(ConnectError::DeviceError));
    assert_eq!(p.error(), "Plain modem: the extension has ended");
    p.ready();
}

/// What it says that makes no sense, or that would keep the transmitter keyed, ends it.
#[test]
fn a_program_that_talks_nonsense_is_ended() {
    let play = |n, from: &mut dyn std::io::Read, mut answers: Answers| {
        let send = |answers: &mut Answers, seconds: usize| {
            let samples = vec![0.5; seconds * SAMPLE_RATE as usize];
            let _ = Unit::<FromAddon>::Samples(samples).write(answers);
        };
        match n {
            1 => drop(answers.write_all(b"Hello, world! I am no extension.")),
            2 => say(
                &mut answers,
                FromAddon::Hello {
                    version: VERSION,
                    text: String::new(),
                    error: Some("no licence".into()),
                },
            ),
            3 => say(
                &mut answers,
                FromAddon::Hello { version: VERSION + 1, text: String::new(), error: None },
            ),
            4 => {
                hello(&mut answers);
                send(&mut answers, 121);
            }
            _ => {
                hello(&mut answers);
                (0..3).for_each(|_| send(&mut answers, 1));
            }
        }
        listen(from, |_| {});
    };
    let p = Played::new(play, || Ok(Radio::default()));
    let errors: Vec<String> = (0..5).map(|_| p.error()).collect();
    assert!(errors[0].contains("is not understood"), "{errors:?}");
    let version = format!("Plain modem: it has version {} of the interface", VERSION + 1);
    let rest = [
        "Plain modem: no licence",
        version.as_str(),
        "Plain modem: the extension wants to send for too long",
        "Plain modem: the extension sends while it sends",
    ];
    assert_eq!(errors[1..], rest);
}

/// The sound card that goes away is opened again, with the same program.
#[test]
fn a_sound_card_that_goes_is_opened_again() {
    let (tx, told) = mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let play = move |n, from: &mut dyn std::io::Read, mut answers: Answers| {
        hello(&mut answers);
        listen(from, |m| {
            if m == ToAddon::Finish {
                say(&mut answers, FromAddon::Finished);
            }
            let _ = tx.lock().unwrap().send((n, m));
        });
    };
    let mut opened = 0;
    let mut p = Played::new(play, move || {
        opened += 1;
        match opened {
            1 => Err(OpenError::Sound(SoundError::NotFound("USB".into()))),
            n => Ok(Radio { gone: n == 2, ..Radio::default() }),
        }
    });
    p.ready();
    assert_eq!(p.error(), "USB, played: unplugged");
    p.ready();
    p.device.close(false);
    assert_eq!(p.events.iter().last().unwrap().event, LinkEvent::Device(DeviceEvent::Closed));
    drop(p);
    let told: Vec<(u32, ToAddon)> = told.iter().collect();
    assert!(told.iter().all(|(n, _)| *n == 1));
    let (_, rest) = told.split_first().unwrap();
    let rest: Vec<&ToAddon> = rest.iter().map(|(_, m)| m).collect();
    assert_eq!(rest, [&ToAddon::Open, &ToAddon::Closed, &ToAddon::Open, &ToAddon::Finish]);
}

/// The whole device with the program of the example: it starts, says what it is, writes to the
/// log and ends with the device. A program that is not there is an error.
#[test]
fn the_device_with_its_program() {
    let open = |program: Result<PathBuf, String>| {
        let (tx, events) = mpsc::channel();
        let start = move || Process::start(program.as_ref()?).map_err(|e| e.to_string());
        let device = AddonDevice::open_with(
            params("9600"),
            startup("DL1XYZ"),
            LinkSink::channel(0, tx),
            Air::join_in(&Default::default(), Place::default()),
            Duration::from_secs(5),
            start,
            || Ok(Radio::default()),
        );
        Played { device, events }
    };
    let mut p = open(Ok(example()));
    let id = |e: &LinkEvent| match e {
        LinkEvent::Device(DeviceEvent::Opened { radio_name, radio_id }) => {
            Some((radio_name.clone(), radio_id.clone()))
        }
        _ => None,
    };
    assert_eq!(p.wait("opened", id), ("Plain modem".into(), "PLAIN:USB".into()));
    let text = |e: &LinkEvent| match e {
        LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, detail }) => {
            Some(detail.clone())
        }
        _ => None,
    };
    assert_eq!(p.wait("ready", text), Detail::Text("USB, 9600 baud".into()));
    let log = |e: &LinkEvent| match e {
        LinkEvent::Device(DeviceEvent::Debug(text)) => Some(text.clone()),
        _ => None,
    };
    assert_eq!(p.wait("log", log), "Plain modem: a modem as simple as can be");
    let begun = Instant::now();
    p.device.close(false);
    assert!(begun.elapsed() < EXIT, "{:?}", begun.elapsed());

    let p = open(Err("example does not exist".into()));
    assert_eq!(p.error(), "Plain modem: example does not exist");
    p.device.command(call(7, "DB0ABC"));
    assert_eq!(p.wait("result", connected), Err(ConnectError::DeviceError));
}

/// A device without a link closes faster than this: its program ends by itself.
const EXIT: Duration = Duration::from_millis(1500);
