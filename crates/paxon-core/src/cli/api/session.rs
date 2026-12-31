//! What goes on between a script or an agent and the core: calls of the functions
//! ([`super::tools`]), several at a time, become commands, and the events of the core their
//! answers. Without input, output and clock of its own.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use config::Config;
use paxcore::{
    ChannelInfo, ChannelNo, Command, ConnStatus, Console, DeviceStatus, DisconnectReason, Event,
    LineMark, PortId, RequestId, SendProtocol, Snapshot,
};
use serde_json::{Map, Value, json};

use super::files::{Fetching, Sending};
use super::folder::Folder;
use super::frames::Frames;
use super::text::{self, Cut, Place};
use super::tools::{self, Args};
use crate::cli::status::{self, Places};

/// Names a call; the caller chooses it.
pub(super) type Key = u64;

/// How long the core has for an answer.
const ANSWER: Duration = Duration::from_secs(10);
/// A connect is waited for so long, a disconnect so long, unless the call says otherwise.
const CONNECT: Duration = Duration::from_secs(45);
const DISCONNECT: Duration = Duration::from_secs(30);
/// The answers of a ping take longer over digipeaters.
const PING: Duration = Duration::from_secs(100);
/// Text has come: it is complete when nothing more comes for so long.
const QUIET: Duration = Duration::from_secs(5);
/// How often text and frames are asked for while a call waits for them.
const AGAIN: Duration = Duration::from_millis(250);
const FRAMES_AGAIN: Duration = Duration::from_secs(1);
/// Lines and frames of an answer.
const LINES: usize = 200;
const MOST_LINES: usize = 2000;
const FRAMES: usize = 100;
/// Stations of an answer.
const STATIONS: usize = 200;
/// The longest text of a `send`, in bytes.
const TEXT: usize = 8 * 1024;
/// So many connects and pings a minute at most: a script or an agent that goes round in
/// circles does not keep the channel busy.
const CALLS: usize = 10;
const MINUTE: Duration = Duration::from_secs(60);
/// Calls at a time.
const JOBS: usize = 50;

/// What a session gives out.
#[derive(Debug)]
pub(super) enum Out {
    /// For the core, on behalf of a call.
    Core { key: Option<Key>, command: Box<Command> },
    /// The end of a call.
    Answer { key: Key, result: Result<Value, String> },
    /// Something has happened (`--api` with events on).
    Note(Value),
}

/// The core while it is connected.
#[derive(Default)]
struct Core {
    program: String,
    /// How long it had been running, and when it told.
    up: Option<(u64, Instant)>,
    settings: Option<(Config, Places)>,
    channels: Option<Vec<ChannelInfo>>,
}

/// A call that has no answer yet.
struct Job {
    key: Key,
    /// The answer of the core it waits for.
    request: Option<RequestId>,
    /// It ends then at the latest.
    until: Instant,
    /// It wants to be looked at then.
    again: Option<Instant>,
    step: Step,
}

/// How far a call is.
enum Step {
    /// Waits for what the core tells at the start.
    Begin(&'static str, Args),
    Status,
    Channels,
    Stations(String),
    Heard,
    PaxNet,
    Frames(Frames),
    Read(Reading),
    /// The place in the journal is asked for, then the text goes out.
    Send {
        text: String,
        read: Reading,
    },
    /// The ports are asked for.
    Ports(Calling),
    /// The connect has gone out; what has ended meanwhile.
    Asked(Calling, Vec<(ChannelNo, DisconnectReason)>),
    Connecting(Calling, ChannelNo),
    /// Up: where its text begins is asked for.
    Up(Calling, ChannelNo),
    Disconnecting(ChannelNo),
    Ping(String),
    SendFile(Sending),
    Fetch(Fetching),
}

/// A connect or a ping.
struct Calling {
    ping: bool,
    call: String,
    port: Option<String>,
    radio: Option<String>,
    my_call: String,
    wait: Duration,
}

/// Text that is read, and waited for.
struct Reading {
    channel: ChannelNo,
    from: Option<Place>,
    lines: usize,
    /// Waits until then; None: not at all.
    over: Option<Instant>,
    until: Option<String>,
    quiet: Option<Duration>,
    /// What there was the last time.
    last: Option<Cut>,
    /// When text of the other station came last.
    came: Option<Instant>,
    /// There is more text than was looked at; it is asked for at `pace` at the earliest.
    more: bool,
    pace: Instant,
    /// The time is over: what comes now is the answer.
    closing: bool,
}

/// What a job looks at: an event, or that time has gone by.
#[derive(Clone, Copy)]
enum What<'a> {
    Event(&'a Event),
    Time,
}

pub(super) struct Session {
    pub(super) folder: Option<Folder>,
    /// The longest a call waits.
    limit: Duration,
    core: Option<Core>,
    jobs: Vec<Job>,
    out: Vec<Out>,
    requests: u32,
    uploads: u64,
    /// When the last connects and pings went out.
    calls: VecDeque<Instant>,
    pub(super) notes: bool,
}

/// The state of a channel in words.
fn state(s: ConnStatus) -> &'static str {
    match s {
        ConnStatus::Disconnected => "disconnected",
        ConnStatus::Disconnecting => "disconnecting",
        ConnStatus::Connecting => "connecting",
        ConnStatus::Connected => "connected",
    }
}

/// "DB0XYZ", "DB0XYZ-7": the SSID 0 is not written.
fn call_of(call: &paxtypes::Callsign) -> String {
    let call = call.to_string();
    call.strip_suffix("-0").unwrap_or(&call).into()
}

fn why(r: DisconnectReason) -> &'static str {
    match r {
        DisconnectReason::Normal => "disconnected",
        DisconnectReason::Busy => "busy: the station refused",
        DisconnectReason::LinkFailure => "link failure: the station did not answer",
    }
}

/// The own callsign of the settings to call as: `given`, or the first one. Only own ones: the
/// station answers for what it sends.
fn my_call(config: &Config, given: Option<&str>) -> Result<String, String> {
    let own = || config.my_calls.iter().map(|c| c.call.as_str());
    let Some(given) = given.map(str::trim).filter(|c| !c.is_empty()) else {
        let first = own().next().map(String::from);
        return first.ok_or_else(|| "no own callsign is set in the settings".into());
    };
    let base = given.split('-').next().unwrap_or_default();
    if ax25::Callsign::parse(given).is_none() || !own().any(|c| c.eq_ignore_ascii_case(base)) {
        let own: Vec<&str> = own().collect();
        return Err(format!("{given} is no own callsign; there are: {}", own.join(", ")));
    }
    Ok(given.to_uppercase())
}

impl Session {
    pub(super) fn new(folder: Option<Folder>, limit: Duration) -> Session {
        Session {
            folder,
            limit,
            core: None,
            jobs: Vec::new(),
            out: Vec::new(),
            requests: 0,
            uploads: 0,
            calls: VecDeque::new(),
            notes: false,
        }
    }

    pub(super) fn take_out(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    /// Whether calls wait for their answers.
    pub(super) fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub(super) fn connected(&self) -> bool {
        self.core.is_some()
    }

    /// When [`Session::time`] is to be called.
    pub(super) fn next(&self) -> Option<Instant> {
        self.jobs.iter().flat_map(|j| [Some(j.until), j.again]).flatten().min()
    }

    /// The core `program` is connected.
    pub(super) fn joined(&mut self, program: String) {
        self.core = Some(Core { program, ..Core::default() });
        self.send(None, Command::Subscribe { channels: None, monitor: false });
        let request = self.request();
        self.send(None, Command::CoreSettings { request });
        let request = self.request();
        self.send(None, Command::Snapshot { request });
    }

    /// The core is gone, and with it the connections made here.
    pub(super) fn lost(&mut self, why: &str) {
        self.core = None;
        for job in std::mem::take(&mut self.jobs) {
            self.out.push(Out::Answer { key: job.key, result: Err(why.into()) });
        }
    }

    /// The core does not know the command a call has sent.
    pub(super) fn not_known(&mut self, key: Key) {
        if let Some(i) = self.jobs.iter().position(|j| j.key == key) {
            self.jobs.remove(i);
            let result = Err("the core is too old for this: update Paxon there".into());
            self.out.push(Out::Answer { key, result });
        }
    }

    /// The answer of a call is no longer wanted.
    pub(super) fn cancel(&mut self, key: Key) {
        self.jobs.retain(|j| j.key != key);
    }

    /// Calls the function `name`.
    pub(super) fn call(&mut self, key: Key, name: &str, args: Map<String, Value>, now: Instant) {
        let begin = || {
            let tool = tools::find(name, self.folder.is_some())?;
            let args = Args::of(tool, args)?;
            if self.jobs.len() >= JOBS {
                return Err(format!("{JOBS} calls wait already"));
            }
            Ok(Step::Begin(tool.name, args))
        };
        match begin() {
            Ok(step) => {
                let job = Job { key, request: None, until: now + ANSWER, again: None, step };
                self.jobs.push(job);
                self.time(now);
            }
            Err(e) => self.out.push(Out::Answer { key, result: Err(e) }),
        }
    }

    /// An event of the core.
    pub(super) fn event(&mut self, event: &Event, now: Instant) {
        self.take(event, now);
        if self.notes
            && let Some(note) = self.note(event)
        {
            self.out.push(Out::Note(note));
        }
        self.look(What::Event(event), now);
    }

    /// Time has gone by.
    pub(super) fn time(&mut self, now: Instant) {
        self.look(What::Time, now);
    }

    fn look(&mut self, what: What, now: Instant) {
        for mut job in std::mem::take(&mut self.jobs) {
            match self.step(&mut job, what, now) {
                Ok(None) if now >= job.until => {
                    let result = Err("the core does not answer".into());
                    self.out.push(Out::Answer { key: job.key, result });
                }
                Ok(None) => self.jobs.push(job),
                Ok(Some(value)) => {
                    self.out.push(Out::Answer { key: job.key, result: Ok(value) });
                }
                Err(e) => self.out.push(Out::Answer { key: job.key, result: Err(e) }),
            }
        }
    }

    fn request(&mut self) -> RequestId {
        self.requests = self.requests.wrapping_add(1);
        RequestId(self.requests)
    }

    fn send(&mut self, key: Option<Key>, command: Command) {
        self.out.push(Out::Core { key, command: Box::new(command) });
    }

    /// Asks the core for `job`, which waits for the answer.
    pub(super) fn ask(&mut self, job: &mut Asking, command: impl FnOnce(RequestId) -> Command) {
        let request = self.request();
        *job.request = Some(request);
        self.send(Some(job.key), command(request));
    }

    /// What the events tell of the core.
    fn take(&mut self, event: &Event, now: Instant) {
        let Some(core) = &mut self.core else { return };
        let settings = |text: &str, numbers: &Option<Vec<Option<PortId>>>| {
            let config = Config::from_toml_tolerant(text).ok()?.value;
            let places = Places::new(&config, numbers.clone());
            Some((config, places))
        };
        match event {
            Event::CoreSettings { settings: s, device_numbers, .. }
            | Event::CoreSettingsChanged { settings: s, device_numbers } => {
                core.settings = settings(s, device_numbers).or(core.settings.take());
            }
            Event::CoreState { up, .. } => core.up = Some((*up, now)),
            Event::Snapshot { snapshot, .. } => {
                core.channels = Some(snapshot.channels.iter().map(|c| c.info.clone()).collect());
            }
            Event::Channel { info } => {
                let channels = core.channels.get_or_insert_default();
                match channels.iter_mut().find(|c| c.channel == info.channel) {
                    Some(c) => *c = info.clone(),
                    None => channels.push(info.clone()),
                }
            }
            _ => {}
        }
    }

    fn channel(&self, no: ChannelNo) -> Option<&ChannelInfo> {
        self.core.as_ref()?.channels.as_ref()?.iter().find(|c| c.channel == no)
    }

    fn state(&self, no: ChannelNo) -> ConnStatus {
        self.channel(no).map(|c| c.status).unwrap_or_default()
    }

    pub(super) fn is_up(&self, no: ChannelNo) -> bool {
        self.state(no) == ConnStatus::Connected
    }

    fn settings(&self) -> Result<&(Config, Places), String> {
        let settings = self.core.as_ref().and_then(|c| c.settings.as_ref());
        settings.ok_or_else(|| "the settings of the core are not known".into())
    }

    /// The port as users name it.
    pub(super) fn port(&self, port: PortId) -> Value {
        match self.settings() {
            Ok((_, places)) if places.node() == Some(port) => "paxnet".into(),
            Ok((_, places)) => places.number(port.0).into(),
            Err(_) => Value::Null,
        }
    }

    /// The port called `name`: its number, its name, or that of the node.
    pub(super) fn port_named(&self, name: &str) -> Result<PortId, String> {
        let (_, places) = self.settings()?;
        let name = name.trim();
        if name.eq_ignore_ascii_case("paxnet") {
            return places.node().ok_or_else(|| "PaxNet does not run on this core".into());
        }
        let is = |name: &str, number: u32, kind: &str, called: &str| {
            number.to_string() == name
                || called.eq_ignore_ascii_case(name)
                // ("AXUDP10093 Link": the name the user has given it)
                || called.split_once(' ').is_some_and(|(_, own)| own.eq_ignore_ascii_case(name))
                || format!("{kind} {called}").eq_ignore_ascii_case(name)
        };
        let mut found = places.devices().filter(|(l, _)| is(name, l.number, &l.kind, &l.name));
        match (found.next(), found.next()) {
            (Some((_, Some(port))), None) => Ok(port),
            (Some((l, None)), None) => Err(format!("port {} is not in use", l.number)),
            (Some(_), Some(_)) => Err(format!("several ports are called {name}: take the number")),
            (None, _) => {
                let line = |(l, _): (&paxon_engine::check::PortLine, _)| {
                    format!("{} {} {}", l.number, l.kind, l.name)
                };
                let there: Vec<String> = places.devices().map(line).collect();
                Err(format!("no port \"{name}\"; there are: {}", there.join(", ")))
            }
        }
    }

    /// Something that has happened, for a script.
    fn note(&self, event: &Event) -> Option<Value> {
        let about = |channel: ChannelNo, name: &str| {
            let info = self.channel(channel);
            json!({
                "event": name,
                "channel": channel.get(),
                "call": info.map(|c| c.call.as_str()),
                "my_call": info.map(|c| c.my_call.as_str()),
            })
        };
        match event {
            Event::Connected { channel, outgoing } => {
                let mut note = about(*channel, "connected");
                note["outgoing"] = (*outgoing).into();
                Some(note)
            }
            Event::Disconnected { channel, reason } => {
                let mut note = about(*channel, "disconnected");
                note["reason"] = why(*reason).into();
                Some(note)
            }
            Event::Output { channel: Console::Channel(channel), kind, text } => Some(json!({
                "event": "text",
                "channel": channel.get(),
                "kind": text::kind(*kind),
                "text": text::plain(text),
            })),
            _ => None,
        }
    }

    /// Goes on with a job; its answer, once there is one.
    fn step(&mut self, job: &mut Job, what: What, now: Instant) -> Result<Option<Value>, String> {
        let answers = |request: &RequestId| job.request == Some(*request);
        match &mut job.step {
            Step::Begin(..) => return self.begin(job, now),
            Step::Status => {
                if let What::Event(Event::Snapshot { request, snapshot }) = what
                    && answers(request)
                {
                    return self.status(snapshot, now).map(Some);
                }
            }
            Step::Channels => {
                if let What::Event(Event::Snapshot { request, snapshot }) = what
                    && answers(request)
                {
                    return Ok(Some(self.channels(snapshot)));
                }
            }
            Step::Stations(search) => {
                if let What::Event(Event::Snapshot { request, snapshot }) = what
                    && answers(request)
                {
                    return Ok(Some(stations(snapshot, search)));
                }
            }
            Step::Heard => {
                if let What::Event(Event::Heard { request, stations, .. }) = what
                    && answers(request)
                {
                    let heard = |s: &paxcore::HeardStation| {
                        json!({
                            "call": s.call, "port": self.port(s.port), "radio": s.radio,
                            "ago": s.ago, "via": s.via, "frames": s.frames,
                            "level": s.signal.map(|s| s.level),
                        })
                    };
                    let list: Vec<Value> = stations.iter().flatten().map(heard).collect();
                    return Ok(Some(json!({ "stations": list })));
                }
            }
            Step::PaxNet => {
                if let What::Event(Event::NodeState { request, state }) = what
                    && answers(request)
                {
                    if state.call.is_empty() {
                        return Err("PaxNet does not run on this core".into());
                    }
                    let (_, places) = self.settings()?;
                    let node = status::paxnet((**state).clone(), places);
                    return serde_json::to_value(node).map(Some).map_err(|e| e.to_string());
                }
            }
            Step::Frames(frames) => {
                if let What::Event(Event::Frames { request, last, frames: came }) = what
                    && answers(request)
                {
                    job.request = None;
                    job.again = Some(now + FRAMES_AGAIN);
                    if frames.take(*last, came, |p| self.port(p)) || now >= frames.over {
                        return Ok(Some(frames.answer()));
                    }
                } else if job.request.is_none() && job.again.is_some_and(|t| now >= t) {
                    let after = Some(frames.after.unwrap_or(0));
                    job.again = None;
                    let mut asking = Asking { key: job.key, request: &mut job.request };
                    self.ask(&mut asking, |request| Command::Frames { request, after });
                }
            }
            Step::Read(_) => return self.read(job, what, now),
            Step::Send { .. } => {
                if let What::Event(Event::JournalPage { request, lines, .. }) = what
                    && answers(request)
                {
                    let step = std::mem::replace(&mut job.step, Step::Status);
                    let Step::Send { text, mut read } = step else { return Ok(None) };
                    let channel = read.channel;
                    let from = lines.last().map(Place::after).unwrap_or_default();
                    self.send(Some(job.key), Command::SendCommand { channel, text });
                    if read.over.is_none() {
                        return Ok(Some(json!({
                            "channel": channel.get(), "next": from.to_string(),
                        })));
                    }
                    read.from = Some(from);
                    job.step = Step::Read(read);
                    self.page(job);
                }
            }
            Step::Ports(_) => {
                if let What::Event(Event::Snapshot { request, snapshot }) = what
                    && answers(request)
                {
                    return self.dial(job, snapshot, now);
                }
            }
            Step::Asked(..) | Step::Connecting(..) | Step::Up(..) => {
                return self.connect(job, what, now);
            }
            Step::Disconnecting(channel) => {
                let answer = |state: &str, reason: Option<&str>| json!({ "channel": channel.get(), "state": state, "reason": reason });
                if let What::Event(Event::Disconnected { channel: c, reason }) = what
                    && c == channel
                {
                    return Ok(Some(answer("disconnected", Some(why(*reason)))));
                }
                if now >= job.until {
                    return Ok(Some(answer(state(self.state(*channel)), None)));
                }
            }
            Step::Ping(call) => {
                if let What::Event(Event::PingResult { request, ms, error }) = what
                    && answers(request)
                {
                    if let Some(e) = error {
                        return Err(format!("{call}: {e}"));
                    }
                    return Ok(Some(json!({ "call": call, "answered": ms.is_some(), "ms": ms })));
                }
            }
            Step::SendFile(sending) => {
                let event = if let What::Event(e) = what { Some(e) } else { None };
                let mut asking = Asking { key: job.key, request: &mut job.request };
                return sending.step(self, &mut asking, event, now, &mut job.until);
            }
            Step::Fetch(fetching) => {
                let What::Event(event) = what else { return Ok(None) };
                let mut asking = Asking { key: job.key, request: &mut job.request };
                return fetching.step(self, &mut asking, event, now, &mut job.until);
            }
        }
        Ok(None)
    }

    /// Begins a call once the core has told what it is about.
    fn begin(&mut self, job: &mut Job, now: Instant) -> Result<Option<Value>, String> {
        let known = |c: &Core| c.settings.is_some() && c.channels.is_some();
        if !self.core.as_ref().is_some_and(known) {
            return Ok(None);
        }
        let Step::Begin(name, args) = std::mem::replace(&mut job.step, Step::Status) else {
            return Ok(None);
        };
        job.until = now + ANSWER;
        let text = |name: &str| args.text(name).map(String::from);
        let limit = self.limit;
        let wait = |unless: Duration| args.seconds("wait").unwrap_or(unless).min(limit);
        let mut asking = Asking { key: job.key, request: &mut job.request };
        let snapshot = |request| Command::Snapshot { request };
        match name {
            "status" => self.ask(&mut asking, snapshot),
            "channels" => {
                job.step = Step::Channels;
                self.ask(&mut asking, snapshot);
            }
            "stations" => {
                job.step = Step::Stations(text("search").unwrap_or_default().to_lowercase());
                self.ask(&mut asking, snapshot);
            }
            "heard" => {
                job.step = Step::Heard;
                self.ask(&mut asking, |request| Command::Heard { request, revision: 0 });
            }
            "paxnet" => {
                job.step = Step::PaxNet;
                self.ask(&mut asking, |request| Command::NodeState { request });
            }
            "monitor" => {
                let port = args.text("port").map(|p| self.port_named(p)).transpose()?;
                let after = args.text("after").map(|a| {
                    let wrong = |_| format!("after: \"{a}\" is no next of an earlier answer");
                    a.trim().parse::<u32>().map_err(wrong)
                });
                let most = args.whole("frames").unwrap_or(FRAMES).clamp(1, MOST_LINES);
                let over = now + wait(Duration::ZERO);
                let calls = text("calls").unwrap_or_default();
                let after = after.transpose()?;
                job.until = over + ANSWER;
                job.step = Step::Frames(Frames::new(calls, port, after, most, over));
                let after = Some(after.unwrap_or(0));
                self.ask(&mut asking, |request| Command::Frames { request, after });
            }
            "read" => {
                let channel = self.channel_of(&args)?;
                let mut read = self.reading(channel, &args, now);
                read.from = args.text("after").map(str::parse).transpose()?;
                read.lines = args.whole("lines").unwrap_or(LINES).clamp(1, MOST_LINES);
                job.until = read.over.unwrap_or(now) + ANSWER;
                job.step = Step::Read(read);
                self.page(job);
            }
            "send" => {
                let channel = self.channel_of(&args)?;
                self.needs_connection(channel)?;
                let mut text = text("text").unwrap_or_default().replace("\r\n", "\n");
                text = text.replace('\r', "\n");
                if text.len() > TEXT {
                    return Err(format!("the text is longer than {TEXT} bytes"));
                }
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                let read = self.reading(channel, &args, now);
                job.until = read.over.unwrap_or(now) + ANSWER;
                job.step = Step::Send { text, read };
                let channel = Console::Channel(channel);
                self.ask(&mut asking, |request| Command::JournalPage {
                    request,
                    channel,
                    before: None,
                    count: 1,
                });
            }
            "connect" | "ping" => {
                let ping = name == "ping";
                let call = text("call").unwrap_or_default().trim().to_uppercase();
                if ax25::parse_path(&call).is_none() {
                    return Err(format!("\"{call}\" is no callsign with digipeaters"));
                }
                let my_call = my_call(&self.settings()?.0, args.text("my_call"))?;
                self.may_call(now)?;
                job.step = Step::Ports(Calling {
                    ping,
                    call,
                    port: text("port"),
                    radio: text("radio"),
                    my_call,
                    wait: if ping { PING } else { wait(CONNECT) },
                });
                self.ask(&mut asking, snapshot);
            }
            "disconnect" => {
                let channel = self.channel_of(&args)?;
                let state = self.state(channel);
                if state == ConnStatus::Disconnected {
                    return Err(format!("channel {channel} has no connection"));
                }
                job.until = now + wait(DISCONNECT);
                job.step = Step::Disconnecting(channel);
                // (asked for again it ends at once)
                let ending = state == ConnStatus::Disconnecting;
                let times = usize::from(!ending) + usize::from(args.is_on("now"));
                for _ in 0..times {
                    self.send(Some(job.key), Command::Disconnect { channel });
                }
            }
            "send_file" => {
                let channel = self.channel_of(&args)?;
                self.needs_connection(channel)?;
                let protocol = protocol(args.text("protocol").unwrap_or("autobin"))?;
                let folder = self.folder.as_ref().ok_or("no folder for files")?;
                let (name, data) = folder.read(args.text("file").unwrap_or_default())?;
                self.uploads += 1;
                let mut sending = Sending::new(channel, self.uploads, name, data, protocol);
                sending.piece(self, &mut asking);
                job.step = Step::SendFile(sending);
            }
            "received_file" => {
                job.step = Step::Fetch(Fetching::new(text("name")));
                let path = String::new();
                self.ask(&mut asking, |request| Command::ListFolder { request, path });
            }
            _ => return Err(format!("no function \"{name}\"")),
        }
        Ok(None)
    }

    fn channel_of(&self, args: &Args) -> Result<ChannelNo, String> {
        let n = args.whole("channel").unwrap_or(0);
        let channel = ChannelNo::new(n).filter(|&c| self.channel(c).is_some());
        channel.ok_or_else(|| format!("there is no channel {n}"))
    }

    fn needs_connection(&self, channel: ChannelNo) -> Result<(), String> {
        if self.is_up(channel) {
            return Ok(());
        }
        Err(format!("channel {channel} is not connected ({})", state(self.state(channel))))
    }

    /// Whether a connect or ping may go out now; it is counted.
    fn may_call(&mut self, now: Instant) -> Result<(), String> {
        while self.calls.front().is_some_and(|t| now.duration_since(*t) >= MINUTE) {
            self.calls.pop_front();
        }
        if self.calls.len() >= CALLS {
            let left = self.calls.front().map_or(MINUTE, |t| MINUTE - now.duration_since(*t));
            return Err(format!(
                "more than {CALLS} connects and pings in a minute; try again in {} seconds",
                left.as_secs() + 1
            ));
        }
        self.calls.push_back(now);
        Ok(())
    }

    fn reading(&self, channel: ChannelNo, args: &Args, now: Instant) -> Reading {
        let wait = args.seconds("wait").filter(|w| !w.is_zero()).map(|w| w.min(self.limit));
        let until = args.text("until").filter(|u| !u.is_empty()).map(String::from);
        let quiet = args.seconds("quiet").or(until.is_none().then_some(QUIET));
        Reading {
            channel,
            from: None,
            lines: LINES,
            over: wait.map(|w| now + w),
            until,
            quiet,
            last: None,
            came: None,
            more: false,
            pace: now,
            closing: false,
        }
    }

    /// Asks for the text of a job that reads.
    fn page(&mut self, job: &mut Job) {
        let Step::Read(r) = &mut job.step else { return };
        r.more = false;
        job.again = None;
        // (a line more than wanted tells whether there are more; what is before the place comes
        // along if there are fewer)
        let count = r.lines + 1;
        let before = r.from.map(|p| p.line + count as u64);
        let channel = Console::Channel(r.channel);
        let mut asking = Asking { key: job.key, request: &mut job.request };
        self.ask(&mut asking, |request| Command::JournalPage { request, channel, before, count });
    }

    fn read(&mut self, job: &mut Job, what: What, now: Instant) -> Result<Option<Value>, String> {
        let Step::Read(r) = &mut job.step else { return Ok(None) };
        match what {
            What::Event(Event::JournalPage { request, lines, .. })
                if job.request == Some(*request) =>
            {
                job.request = None;
                r.pace = now + AGAIN;
                let last = lines.last().map(|l| l.no);
                let from = *r.from.get_or_insert_with(|| {
                    // the last ones of those there are
                    let first = lines.len().saturating_sub(r.lines);
                    lines.get(first).map_or(Place::default(), |l| Place::line(l.no))
                });
                if last.is_some_and(|l| from.line > l + 1) {
                    return Err(
                        "the text of the channel has begun anew: read it without after".to_string()
                    );
                }
                let cut = text::cut(lines, from, r.lines);
                let before = r.last.as_ref().map_or(0, |c| c.received.len());
                if cut.received.len() > before {
                    r.came = Some(now);
                }
                r.last = Some(cut);
            }
            What::Event(Event::Output { channel: Console::Channel(c), .. }) if *c == r.channel => {
                r.more = true;
            }
            _ => {}
        }
        if job.request.is_some() {
            return Ok(None);
        }
        let Some(cut) = &r.last else { return Ok(None) };
        let over = r.over.is_none_or(|t| now >= t);
        let gone = self.state(r.channel) == ConnStatus::Disconnected;
        let found = r.until.as_ref().is_some_and(|u| cut.received.contains(u));
        let quiet = r.came.zip(r.quiet).map(|(came, quiet)| came + quiet);
        let ended = if cut.more {
            Some("lines")
        } else if r.over.is_some() && found {
            Some("until")
        } else if r.more && (gone || over) && !r.closing {
            r.closing = true;
            self.page(job);
            return Ok(None);
        } else if r.over.is_some() && gone {
            Some("disconnected")
        } else if over {
            r.over.map(|_| "time")
        } else if r.more {
            if now >= r.pace {
                self.page(job);
            } else {
                job.again = Some(r.pace);
            }
            return Ok(None);
        } else if quiet.is_some_and(|t| now >= t) {
            Some("quiet")
        } else {
            job.again = quiet.into_iter().chain(r.over).min();
            return Ok(None);
        };
        let mut answer = json!({
            "channel": r.channel.get(),
            "state": state(self.state(r.channel)),
            "text": cut.blocks,
            "next": cut.next.to_string(),
        });
        if let Some(ended) = ended {
            answer["ended"] = ended.into();
        }
        Ok(Some(answer))
    }

    /// Sends a connect or a ping, now that the ports are known.
    fn dial(
        &mut self,
        job: &mut Job,
        snapshot: &Snapshot,
        now: Instant,
    ) -> Result<Option<Value>, String> {
        let Step::Ports(c) = std::mem::replace(&mut job.step, Step::Status) else {
            return Ok(None);
        };
        let ready = |port: PortId| {
            snapshot.ports.iter().any(|p| p.port == port && p.status == DeviceStatus::Ready)
        };
        let port = match &c.port {
            Some(name) => self.port_named(name)?,
            None => {
                let (_, places) = self.settings()?;
                let there: Vec<(String, PortId)> = places
                    .devices()
                    .filter_map(|(l, p)| Some((format!("{} {}", l.number, l.name), p?)))
                    .filter(|(_, p)| ready(*p))
                    .collect();
                match there.as_slice() {
                    [(_, port)] => *port,
                    [] => return Err("no port is ready; status shows why".into()),
                    several => {
                        let names: Vec<&str> = several.iter().map(|(n, _)| n.as_str()).collect();
                        return Err(format!("which port? There are: {}", names.join(", ")));
                    }
                }
            }
        };
        let radio = match &c.radio {
            None => None,
            Some(name) => {
                let of_port = snapshot.ports.iter().find(|p| p.port == port);
                let radios = of_port.and_then(|p| p.radio.as_ref()).map(|r| r.ports.as_slice());
                let radios = radios.unwrap_or_default();
                let named = |r: &&paxcore::RadioPort| {
                    r.id.eq_ignore_ascii_case(name) || r.name.eq_ignore_ascii_case(name)
                };
                let found = radios.iter().find(named).ok_or_else(|| {
                    let ids: Vec<&str> = radios.iter().map(|r| r.id.as_str()).collect();
                    format!("no radio channel \"{name}\"; there are: {}", ids.join(", "))
                })?;
                Some(found.handle)
            }
        };
        job.until = now + c.wait;
        let (my_call, path) = (c.my_call.clone(), c.call.clone());
        let mut asking = Asking { key: job.key, request: &mut job.request };
        if c.ping {
            self.ask(&mut asking, |request| Command::Ping { request, port, my_call, path });
            job.step = Step::Ping(c.call);
            return Ok(None);
        }
        self.ask(&mut asking, |request| Command::Connect {
            request,
            channel: None,
            port,
            radio,
            my_call,
            path,
        });
        job.step = Step::Asked(c, Vec::new());
        Ok(None)
    }

    /// Goes on with a connect that has gone out.
    fn connect(
        &mut self,
        job: &mut Job,
        what: What,
        now: Instant,
    ) -> Result<Option<Value>, String> {
        let failed = |c: &Calling, r: DisconnectReason| format!("{}: {}", c.call, why(r));
        match (&mut job.step, what) {
            (Step::Asked(_, gone), What::Event(Event::Disconnected { channel, reason })) => {
                gone.push((*channel, *reason));
            }
            (
                Step::Asked(c, gone),
                What::Event(Event::ConnectResult { request, channel, result }),
            ) if job.request == Some(*request) => {
                result.map_err(|e| format!("{}: {e}", c.call))?;
                let channel = channel.ok_or("the core has no channel")?;
                if let Some((_, reason)) = gone.iter().find(|(c, _)| *c == channel) {
                    return Err(failed(c, *reason));
                }
                let Step::Asked(c, _) = std::mem::replace(&mut job.step, Step::Status) else {
                    return Ok(None);
                };
                if self.is_up(channel) {
                    self.came_up(job, c, channel, now);
                } else {
                    job.step = Step::Connecting(c, channel);
                }
            }
            (
                Step::Connecting(c, channel),
                What::Event(Event::Disconnected { channel: d, reason }),
            ) if channel == d => {
                return Err(failed(c, *reason));
            }
            (Step::Connecting(_, channel), What::Event(Event::Connected { channel: d, .. }))
                if channel == d =>
            {
                let channel = *channel;
                let Step::Connecting(c, _) = std::mem::replace(&mut job.step, Step::Status) else {
                    return Ok(None);
                };
                self.came_up(job, c, channel, now);
            }
            (Step::Connecting(c, channel), _) if now >= job.until => {
                return Ok(Some(json!({
                    "channel": channel.get(), "state": state(self.state(*channel)), "call": c.call,
                })));
            }
            (Step::Up(c, channel), What::Event(Event::JournalPage { request, lines, .. }))
                if job.request == Some(*request) =>
            {
                let up = lines.iter().rev().find(|l| l.mark == Some(LineMark::Connected));
                let next = up
                    .map(|l| Place::line(l.no + 1))
                    .or(lines.last().map(Place::after))
                    .unwrap_or_default();
                let info = self.channel(*channel);
                return Ok(Some(json!({
                    "channel": channel.get(),
                    "state": state(self.state(*channel)),
                    "call": info.map_or(c.call.as_str(), |i| i.call.as_str()),
                    "my_call": info.map_or(c.my_call.as_str(), |i| i.my_call.as_str()),
                    "next": next.to_string(),
                })));
            }
            _ => {}
        }
        Ok(None)
    }

    /// A connection is up: asks where its text begins.
    fn came_up(&mut self, job: &mut Job, c: Calling, channel: ChannelNo, now: Instant) {
        job.until = now + ANSWER;
        job.step = Step::Up(c, channel);
        let channel = Console::Channel(channel);
        let mut asking = Asking { key: job.key, request: &mut job.request };
        self.ask(&mut asking, |request| Command::JournalPage {
            request,
            channel,
            before: None,
            count: LINES,
        });
    }

    fn status(&self, snapshot: &Snapshot, now: Instant) -> Result<Value, String> {
        let (config, places) = self.settings()?;
        let mut ports = Vec::new();
        for (place, line) in places.states(snapshot).into_iter().enumerate() {
            if line.kind == "node" {
                continue;
            }
            let port = places.port(place);
            let there = snapshot.ports.iter().find(|p| Some(p.port) == port);
            let radios = there.and_then(|p| p.radio.as_ref()).map(|r| r.ports.as_slice());
            let radios: Vec<Value> = (radios.unwrap_or_default().iter())
                .map(|r| json!({ "id": r.id, "name": r.name }))
                .collect();
            let mut port = serde_json::to_value(line).map_err(|e| e.to_string())?;
            if !radios.is_empty() {
                port["radio"] = radios.into();
            }
            ports.push(port);
        }
        let call = |c: &config::MyCall| {
            let with = |s: &u8| if *s == 0 { c.call.clone() } else { format!("{}-{s}", c.call) };
            c.ssids.iter().map(with).collect::<Vec<_>>()
        };
        let node = config.running_paxnet().map(|n| n.calls());
        let core = self.core.as_ref();
        let up = core.and_then(|c| c.up);
        let connections =
            snapshot.channels.iter().filter(|c| c.info.status != ConnStatus::Disconnected);
        Ok(json!({
            "program": core.map(|c| c.program.as_str()),
            "uptime": up.map(|(up, told)| up + now.duration_since(told).as_secs()),
            "my_calls": config.my_calls.iter().flat_map(call).collect::<Vec<_>>(),
            "ports": ports,
            "paxnet": node.map(|calls| calls.iter().map(call_of).collect::<Vec<_>>()),
            "connections": connections.count(),
        }))
    }

    fn channels(&self, snapshot: &Snapshot) -> Value {
        let used = snapshot.channels.iter().filter(|c| c.info.status != ConnStatus::Disconnected);
        let one = |c: &paxcore::ChannelSnapshot| {
            let i = &c.info;
            let mut v = json!({
                "channel": i.channel.get(),
                "state": state(i.status),
                "call": i.call,
                "via": i.digis,
                "my_call": i.my_call,
                "type": i.station_type,
                "port": self.port(i.port),
                "outgoing": i.outgoing,
            });
            if !c.send_queue.is_empty() {
                v["sending"] = json!(c.send_queue);
            }
            if let Some(t) = &c.transfer {
                v["transfer"] = json!({ "file": t.file_name, "bytes": t.bytes, "total": t.total });
            }
            v
        };
        json!({ "channels": used.map(one).collect::<Vec<_>>() })
    }
}

/// The key of a job and the answer it waits for.
pub(super) struct Asking<'a> {
    pub(super) key: Key,
    pub(super) request: &'a mut Option<RequestId>,
}

impl Session {
    /// Sends a command on behalf of a job, without an answer.
    pub(super) fn tell(&mut self, job: &Asking, command: Command) {
        self.send(Some(job.key), command);
    }
}

fn protocol(name: &str) -> Result<SendProtocol, String> {
    Ok(match name.to_lowercase().as_str() {
        "autobin" => SendProtocol::AutoBin,
        "didadit" => SendProtocol::Didadit,
        "yapp" => SendProtocol::Yapp,
        "7plus" => SendProtocol::SevenPlus,
        "gotext" => SendProtocol::GoText,
        "text" => SendProtocol::Text,
        _ => {
            return Err(format!(
                "no protocol \"{name}\"; there are: autobin, didadit, yapp, 7plus, gotext, text"
            ));
        }
    })
}

/// The stations with `search` in callsign, name or notes. Their passwords stay in the core.
fn stations(snapshot: &Snapshot, search: &str) -> Value {
    let has = |t: &str| t.to_lowercase().contains(search);
    let there = snapshot.stations.iter().flatten();
    let found: Vec<&paxcore::Station> =
        there.filter(|s| has(&s.call) || has(&s.name) || has(&s.notes)).collect();
    let one = |s: &&paxcore::Station| json!({ "call": s.call, "name": s.name, "type": s.station_type, "notes": s.notes });
    let list: Vec<Value> = found.iter().take(STATIONS).map(one).collect();
    json!({ "found": found.len(), "stations": list })
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
