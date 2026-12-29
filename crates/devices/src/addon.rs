//! A modem that is an extension (`paxon_addon`): a program of its own beside the core, with a
//! layer 2 of its own as a hostmode TNC. The sound card and the PTT stay here: the program gets
//! the samples recorded and gives those to be sent, so whatever it does, the transmitter goes
//! off with the last sample.
//!
//! The clock of the modem is the stream of the samples, so all of them go over, while the
//! transmitter is keyed too. After each block the device waits a moment for what follows from
//! it: an answer that is due goes out at once, not with the next block.
//!
//! A program that ends, says nothing any more or is not understood takes its links with it; it
//! is started again as a sound card that has gone is opened again.

mod process;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use paxon_addon::message::{End, Ending, Frame, FrameKind};
use paxon_addon::{FromAddon, OLDEST, SAMPLE_RATE, ToAddon, Unit, VERSION};

use process::Process;

use crate::air::Air;
use crate::link::{
    ConnectError, DiscLevel, FrameType, LinkCommand, LinkDevice, LinkEvent, LinkSink, LinkStatus,
    MonitorFrame, RadioId, RadioPort, Reason, Refusal, Startup, monitor,
};
use crate::shutdown::{CloseLimits, Handle, StopFlags};
use crate::sound::{Card, Sound};
use crate::{Detail, DeviceEvent, DeviceStatus, ModemStage, ModemView, OpenError, REOPEN_INTERVAL};

pub use crate::sound::SoundParams;

/// The settings of the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonParams {
    /// The program, or why there is none.
    pub program: Result<PathBuf, String>,
    /// The name of the modem, as it is shown.
    pub name: String,
    /// What the stored names of its radio channel begin with.
    pub radio: String,
    /// The values of its settings.
    pub settings: BTreeMap<String, String>,
    pub sound: SoundParams,
    /// The transmit level in percent of full scale, 1..100.
    pub level: u8,
}

impl AddonParams {
    /// Stored: the recording device with its channel.
    pub fn radio_id(&self) -> String {
        format!("{}:{}", self.radio, self.sound.id())
    }

    /// The peak of what is sent.
    fn peak(&self) -> f32 {
        f32::from(self.level.clamp(1, 100)) / 100.0
    }
}

/// A read of the sound card without samples returns after this.
const READ_TIMEOUT: Duration = Duration::from_millis(100);
/// So long the device waits after a block of samples for what follows from it.
const ANSWER: Duration = Duration::from_millis(20);
/// The program may take so long to start and to say so (a virus scanner reads it before).
const HELLO_TIMEOUT: Duration = Duration::from_secs(20);
/// A program that has not worked off a block of samples after this hangs.
const HANGS: Duration = Duration::from_secs(10);
/// The longest transmission.
const MAX_SENDING: Duration = Duration::from_secs(120);
/// How much longer than its samples a transmission is taken to be on the air at most, for the
/// other modems on the transceiver; they are told when it has ended.
const AIR_MARGIN: Duration = Duration::from_secs(1);
/// Once the device closes, the link gets this long to say so to the other side.
const CLOSE_LINK: Duration = Duration::from_secs(12);
/// The tone to set the transmit level by, in Hz, as strong as the peaks of what is sent.
const TONE: f32 = 1500.0;
/// The longest, in seconds.
const MAX_TONE: u32 = 600;
/// It goes to the sound card in blocks, so far ahead of what is played.
const TONE_BLOCK: Duration = Duration::from_millis(100);
const TONE_AHEAD: Duration = Duration::from_millis(400);
/// The bytes of a frame of the status bar.
const FRAME: u32 = 256;

/// What has failed.
enum Lost {
    Sound(String),
    Program(String),
}

/// A link of the program.
struct Link {
    handle: u16,
    /// What the core was told last of how it stands.
    status: Option<LinkStatus>,
}

/// The device between the core, the program and the sound card.
struct Bridge {
    params: AddonParams,
    sink: LinkSink,
    air: Air,
    /// How long it waits for the answer to a block.
    answer: Duration,
    process: Option<Process>,
    /// What the program says of itself in the status.
    text: String,
    calls: Vec<String>,
    monitor: u32,
    /// The links and requests the program knows, to end them with it.
    links: Vec<Link>,
    /// (with the own call)
    connects: Vec<(u32, String)>,
    pings: Vec<u32>,
    /// When what is not worked off yet was handed over ([`FromAddon::Heard`]).
    unheard: VecDeque<Instant>,
    /// Somebody is on the air; nothing hinders that something is sent.
    busy: bool,
    free: bool,
    /// What the program was told of the other modems.
    others: (bool, bool),
    /// A transmission that waits for another modem on the transceiver.
    ready: Option<Vec<f32>>,
    /// The transmitter is on for the modem, or for the tone.
    sending: bool,
    /// Blocks of the tone still to be sent, and until when those sent are played.
    tone: u32,
    tone_until: Option<Instant>,
    finished: bool,
}

impl Bridge {
    fn new(params: AddonParams, startup: &Startup, sink: LinkSink, air: Air) -> Bridge {
        Bridge {
            params,
            sink,
            air,
            answer: ANSWER,
            process: None,
            text: String::new(),
            calls: startup.own_calls.concat(),
            monitor: startup.monitor,
            links: Vec::new(),
            connects: Vec::new(),
            pings: Vec::new(),
            unheard: VecDeque::new(),
            busy: false,
            free: false,
            others: (false, false),
            ready: None,
            sending: false,
            tone: 0,
            tone_until: None,
            finished: false,
        }
    }

    fn status_text(&self) -> String {
        let card = self.params.sound.text();
        if self.text.is_empty() { card } else { format!("{card}, {}", self.text) }
    }

    fn tell(&self, message: ToAddon) {
        if let Some(p) = &self.process
            && let Err(e) = p.send(&Unit::Message(message))
        {
            self.sink.debug(format!("{}: {e}", self.params.name));
        }
    }

    /// The program has started: says hello and waits for the answer.
    fn greet(&mut self, process: Process, flags: &StopFlags) -> Result<(), String> {
        self.process = Some(process);
        self.unheard.clear();
        (self.busy, self.free, self.others) = (false, false, (false, false));
        self.tell(ToAddon::Hello {
            version: VERSION,
            settings: self.params.settings.clone(),
            monitor: self.monitor,
            calls: self.calls.clone(),
        });
        let until = Instant::now() + HELLO_TIMEOUT;
        while Instant::now() < until && !flags.stopped() {
            let Some(p) = &mut self.process else { break };
            match p.receive(READ_TIMEOUT)? {
                Some(Unit::Message(FromAddon::Hello { error: Some(e), .. })) => return Err(e),
                Some(Unit::Message(FromAddon::Hello { version, text, .. })) => {
                    if !(OLDEST..=VERSION).contains(&version) {
                        return Err(format!("it has version {version} of the interface"));
                    }
                    self.text = text;
                    return Ok(());
                }
                Some(_) => return Err("the extension does not say hello".into()),
                None => {}
            }
        }
        Err("the extension does not answer".into())
    }

    /// The sound card is open.
    fn opened(&mut self, sound: &dyn Sound) {
        if let Some((input, output)) = sound.devices() {
            self.air.set_devices(&input, &output);
        }
        self.tell(ToAddon::Open);
        let (name, radio_id) = (self.params.name.clone(), self.params.radio_id());
        self.sink
            .device(DeviceEvent::Opened { radio_name: name.clone(), radio_id: radio_id.clone() });
        let port = RadioPort { name: name.clone(), handle: RadioId::Only, id: radio_id };
        self.sink.send(LinkEvent::Info {
            device_name: name,
            version: String::new(),
            ports: vec![port],
            pactor_channel: None,
        });
        self.sink.status(DeviceStatus::Ready, Detail::Text(self.status_text()));
    }

    /// The sound card or the program has gone: nothing is sent any more.
    fn silent(&mut self) {
        self.air.set_dcd(false);
        if self.sending {
            let now = Instant::now();
            self.air.send(now, now);
        }
        (self.ready, self.sending) = (None, false);
        (self.tone, self.tone_until) = (0, None);
    }

    /// The program has gone, and all it had with it.
    fn program_gone(&mut self) {
        self.process = None;
        for Link { handle, .. } in std::mem::take(&mut self.links) {
            let reason = Reason::LinkFailure;
            self.sink.send(LinkEvent::Disconnected { handle, reason, path: None });
        }
        for (request, _) in std::mem::take(&mut self.connects) {
            self.not_connected(request, ConnectError::DeviceError);
        }
        for request in std::mem::take(&mut self.pings) {
            self.not_pinged(request);
        }
    }

    fn not_connected(&self, request: u32, e: ConnectError) {
        self.sink.send(LinkEvent::ConnectResult { request, result: Err(e) });
    }

    fn not_pinged(&self, request: u32) {
        let result = Err(ConnectError::DeviceError);
        self.sink.send(LinkEvent::Pinged { request, result });
    }

    /// Runs until the device is closed.
    fn run(
        &mut self,
        sound: &mut dyn Sound,
        commands: &Receiver<LinkCommand>,
        flags: &StopFlags,
    ) -> Result<(), Lost> {
        while !flags.stopped() {
            while let Ok(c) = commands.try_recv() {
                self.command(c);
            }
            self.step(sound, READ_TIMEOUT)?;
        }
        while let Ok(c) = commands.try_recv() {
            self.command(c);
        }
        self.tone = 0;
        self.tell(ToAddon::Finish);
        let until = Instant::now() + CLOSE_LINK;
        while !self.is_quiet() && !flags.abandoned() && Instant::now() < until {
            flags.alive();
            self.step(sound, READ_TIMEOUT)?;
        }
        Ok(())
    }

    /// Nothing is left to be sent.
    fn is_quiet(&self) -> bool {
        self.finished && self.ready.is_none() && !self.sending
    }

    /// Waits `pause` before what has failed is tried again; without it nothing can be done.
    /// False: the device is closed meanwhile.
    fn wait(
        &mut self,
        commands: &Receiver<LinkCommand>,
        flags: &StopFlags,
        pause: Duration,
    ) -> bool {
        let until = Instant::now() + pause;
        while !flags.stopped() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            match commands.recv_timeout(left.min(READ_TIMEOUT)) {
                Ok(c) => self.command(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
            if self.process.is_some() && self.take(Duration::ZERO).is_err() {
                self.program_gone();
            }
        }
        false
    }

    /// Hands over what the sound card has recorded and does what follows from it.
    fn step(&mut self, sound: &mut dyn Sound, timeout: Duration) -> Result<(), Lost> {
        self.tell_others();
        if let Some(block) = sound.read(timeout).map_err(Lost::Sound)? {
            self.hand_over(block);
            self.take(self.answer)?;
        }
        if self.sending && !sound.sends() {
            // what was recorded until now belongs to the transmission
            while let Some(block) = sound.read(Duration::ZERO).map_err(Lost::Sound)? {
                self.hand_over(block);
            }
            self.sending = false;
            let now = Instant::now();
            self.air.send(now, now);
            if self.tone_until.take().is_none() {
                self.unheard.push_back(now);
                self.tell(ToAddon::Sent);
                self.take(self.answer)?;
            }
            self.tell_others();
        }
        self.take(Duration::ZERO)?;
        if self.unheard.front().is_some_and(|t| t.elapsed() > HANGS) {
            return Err(Lost::Program("the extension does not answer".into()));
        }
        self.transmit(sound).map_err(Lost::Sound)?;
        self.send_tone(sound).map_err(Lost::Sound)
    }

    fn hand_over(&mut self, mut block: Vec<f32>) {
        if self.others.1 {
            // it is the own tone, or another modem of our own
            block.fill(0.0);
        }
        self.unheard.push_back(Instant::now());
        if let Some(p) = &self.process
            && let Err(e) = p.send(&Unit::Samples(block))
        {
            self.sink.debug(format!("{}: {e}", self.params.name));
        }
    }

    /// Tells the program what the other modems on the transceiver do; the own tone is one of
    /// them.
    fn tell_others(&mut self) {
        let send = self.tone_until.is_some() || self.air.others_send(Instant::now()).is_some();
        let others = (self.air.others_hear(), send);
        if others != self.others {
            self.others = others;
            self.tell(ToAddon::Others { hear: others.0, send: others.1 });
        }
    }

    /// Takes what the program says, for `timeout` or until all blocks are worked off.
    fn take(&mut self, timeout: Duration) -> Result<(), Lost> {
        let until = Instant::now() + timeout;
        loop {
            let wait = if self.unheard.is_empty() {
                Duration::ZERO
            } else {
                until.saturating_duration_since(Instant::now())
            };
            let Some(p) = &mut self.process else { return Ok(()) };
            let unit = p.receive(wait).map_err(Lost::Program)?;
            for line in p.lines() {
                self.sink.debug(format!("{}: {line}", self.params.name));
            }
            match unit {
                Some(Unit::Samples(samples)) => self.ready_to_send(samples)?,
                Some(Unit::Message(m)) => self.told(m),
                None => return Ok(()),
            }
        }
    }

    fn ready_to_send(&mut self, samples: Vec<f32>) -> Result<(), Lost> {
        let error = if length(&samples) > MAX_SENDING {
            "the extension wants to send for too long"
        } else if self.ready.is_some() || (self.sending && self.tone_until.is_none()) {
            "the extension sends while it sends"
        } else {
            self.ready = (!samples.is_empty()).then_some(samples);
            return Ok(());
        };
        Err(Lost::Program(error.into()))
    }

    fn told(&mut self, message: FromAddon) {
        match message {
            FromAddon::Heard => drop(self.unheard.pop_front()),
            FromAddon::Channel { busy, free } => {
                (self.busy, self.free) = (busy, free);
                self.air.set_dcd(busy);
            }
            FromAddon::ConnectResult { request, handle, busy } => {
                let at = self.connects.iter().position(|c| c.0 == request);
                let Some((_, my_call)) = at.map(|at| self.connects.remove(at)) else { return };
                let result = match handle {
                    Some(handle) => {
                        self.links.push(Link { handle, status: None });
                        Ok((handle, my_call))
                    }
                    None if busy => Err(ConnectError::NoFreeChannel),
                    None => Err(ConnectError::DeviceError),
                };
                self.sink.send(LinkEvent::ConnectResult { request, result });
            }
            FromAddon::Connected { handle, path } => {
                self.sink.send(LinkEvent::Connected { handle, path });
            }
            FromAddon::Incoming { handle, path, my_call } => {
                self.links.push(Link { handle, status: None });
                let (connect_text, radio) = (true, Some(RadioId::Only));
                let event = LinkEvent::Incoming { handle, path, my_call, connect_text, radio };
                self.sink.send(event);
            }
            FromAddon::Disconnected { handle, why } => {
                self.links.retain(|l| l.handle != handle);
                let reason = match why {
                    End::Normal => Reason::Normal,
                    End::Busy => Reason::Busy,
                    End::Failure => Reason::LinkFailure,
                };
                self.sink.send(LinkEvent::Disconnected { handle, reason, path: None });
            }
            FromAddon::Data { handle, data } => {
                self.sink.send(LinkEvent::Data { handle, data });
            }
            FromAddon::Link { handle, up, ending, waiting, wanted } => {
                let Some(link) = self.links.iter_mut().find(|l| l.handle == handle) else { return };
                let status = LinkStatus {
                    state: if up { 4 } else { 1 },
                    ax25_state: 0,
                    unack: waiting.div_ceil(FRAME) as usize,
                    tries: 0,
                    max_frame: None,
                    frack: None,
                    disconnecting: ending,
                    window: Some(wanted.div_ceil(FRAME) as usize),
                };
                if link.status.replace(status) != Some(status) {
                    self.sink.send(LinkEvent::LinkStatus { handle, status });
                }
            }
            FromAddon::Pinged { request, answered } => {
                self.pings.retain(|r| *r != request);
                let result = answered.ok_or(ConnectError::DeviceError);
                self.sink.send(LinkEvent::Pinged { request, result });
            }
            FromAddon::View { request, view } => {
                self.sink.send(LinkEvent::View { request, view });
            }
            FromAddon::Signal { signal } => {
                self.sink.device(DeviceEvent::Signal(signal));
            }
            FromAddon::Monitor { frame } => {
                self.sink.send(LinkEvent::Monitor(monitor_frame(frame)));
            }
            FromAddon::Local { text } if self.monitor & monitor::LOCAL != 0 => {
                let title = format!("[{}]", self.params.name);
                self.sink.send(LinkEvent::LocalMonitor { title, text: format!("  {text}\r") });
            }
            FromAddon::Finished => self.finished = true,
            FromAddon::Hello { .. } | FromAddon::Local { .. } | FromAddon::Unknown => {}
        }
    }

    /// Hands the sound card what the modem wants to send, once the transceiver is free.
    fn transmit(&mut self, sound: &mut dyn Sound) -> Result<(), String> {
        let Some(samples) = &self.ready else { return Ok(()) };
        let now = Instant::now();
        if self.sending || !self.air.send(now, now + length(samples) + AIR_MARGIN) {
            return Ok(());
        }
        let peak = self.params.peak();
        let level = |x: &f32| if x.is_finite() { (x * peak).clamp(-1.0, 1.0) } else { 0.0 };
        let samples: Vec<f32> = samples.iter().map(level).collect();
        self.ready = None;
        self.sending = true;
        sound.send(&samples)
    }

    /// Sends the tone on, begun once nobody is on the air.
    fn send_tone(&mut self, sound: &mut dyn Sound) -> Result<(), String> {
        let free = self.free
            && !self.busy
            && !self.sending
            && self.ready.is_none()
            && self.others == (false, false);
        if self.tone > 0 && self.tone_until.is_none() && !free {
            return Ok(());
        }
        let now = Instant::now();
        while self.tone > 0 {
            let from = self.tone_until.unwrap_or(now).max(now);
            let until = from + TONE_BLOCK;
            if until > now + TONE_AHEAD || !self.air.send(now, until + AIR_MARGIN) {
                break;
            }
            // (whole periods fit a block)
            let count = (TONE_BLOCK.as_secs_f32() * SAMPLE_RATE as f32) as usize;
            let peak = self.params.peak();
            let step = std::f32::consts::TAU * TONE / SAMPLE_RATE as f32;
            let block: Vec<f32> = (0..count).map(|i| peak * (step * i as f32).sin()).collect();
            sound.send(&block)?;
            self.tone -= 1;
            (self.sending, self.tone_until) = (true, Some(until));
        }
        Ok(())
    }

    fn command(&mut self, c: LinkCommand) {
        let now = Instant::now();
        let message = match c {
            LinkCommand::Connect { request, path, my_calls, deadline, .. } => {
                let my_call = match my_calls.into_iter().next() {
                    _ if now > deadline => {
                        return self.not_connected(request, ConnectError::Timeout);
                    }
                    _ if self.process.is_none() => {
                        return self.not_connected(request, ConnectError::DeviceError);
                    }
                    None => return self.not_connected(request, ConnectError::NoSsid),
                    Some(call) => call,
                };
                self.connects.push((request, my_call.clone()));
                ToAddon::Connect { request, path, my_call }
            }
            LinkCommand::Accept { handle } => ToAddon::Accept { handle },
            LinkCommand::Refuse { handle, how } => {
                self.links.retain(|l| l.handle != handle);
                let text = match how {
                    Refusal::Busy { text } => text,
                    Refusal::Ignore => Vec::new(),
                };
                ToAddon::Refuse { handle, text }
            }
            LinkCommand::Disconnect { handle, level } => {
                let how = match level {
                    DiscLevel::End => Ending::AfterData,
                    DiscLevel::Cancel => Ending::Now,
                    DiscLevel::Kill => Ending::Forget,
                };
                ToAddon::Disconnect { handle, how }
            }
            LinkCommand::Send { handle, data } => {
                // (the core counts what it has handed over until it hears of it)
                if let Some(link) = self.links.iter_mut().find(|l| l.handle == handle) {
                    link.status = None;
                }
                ToAddon::Send { handle, data }
            }
            LinkCommand::Hold { handle, on } => ToAddon::Hold { handle, on },
            LinkCommand::OwnCalls(calls) => {
                self.calls = calls.concat();
                ToAddon::Calls { calls: self.calls.clone() }
            }
            LinkCommand::Monitor(flags) => {
                self.monitor = flags;
                ToAddon::Monitor { flags }
            }
            LinkCommand::SendUi { dest, my_call, text, .. } => {
                ToAddon::SendUi { path: dest, my_call, text }
            }
            LinkCommand::Ping { request, my_call, path, deadline } => {
                if self.process.is_none() {
                    return self.not_pinged(request);
                }
                self.pings.push(request);
                let within = deadline.saturating_duration_since(now).as_millis();
                let within = within.try_into().unwrap_or(u32::MAX);
                ToAddon::Ping { request, my_call, path, within }
            }
            LinkCommand::TestSignal(seconds) => {
                let blocks = 1000 / TONE_BLOCK.as_millis() as u32;
                self.tone = seconds.min(MAX_TONE) * blocks;
                return;
            }
            LinkCommand::View { request } => {
                if self.process.is_none() {
                    let view = ModemView { stage: ModemStage::Closed, ..ModemView::default() };
                    self.sink.send(LinkEvent::View { request, view: Box::new(view) });
                    return;
                }
                ToAddon::View { request }
            }
            LinkCommand::InitCommands(_)
            | LinkCommand::DeinitCommands(_)
            | LinkCommand::PactorBreakIn { .. }
            | LinkCommand::PactorChangeOver { .. } => return,
        };
        self.tell(message);
    }
}

fn length(samples: &[f32]) -> Duration {
    Duration::from_secs_f64(samples.len() as f64 / f64::from(SAMPLE_RATE))
}

fn monitor_frame(f: Frame) -> MonitorFrame {
    MonitorFrame {
        src: f.source,
        dest: f.target,
        digis: f.via,
        pid: f.pid,
        kind: match f.kind {
            FrameKind::Sabm => FrameType::Sabm,
            FrameKind::Ua => FrameType::Ua,
            FrameKind::Disc => FrameType::Disc,
            FrameKind::I => FrameType::I,
            FrameKind::Ui => FrameType::Ui,
            FrameKind::Test => FrameType::Test,
        },
        command: f.kind != FrameKind::Ua,
        sent: f.sent,
        text: f.text,
        ..MonitorFrame::default()
    }
}

/// The running device.
pub struct AddonDevice(Handle<LinkCommand>);

impl AddonDevice {
    /// Starts the program and opens the sound card and the PTT in the device thread. It reports
    /// `Init`, then `Opened`, [`LinkEvent::Info`] and `Ready`; when one of them cannot be used
    /// or goes away, `Error`, and it tries again every [`REOPEN_INTERVAL`].
    pub fn open(params: AddonParams, startup: Startup, sink: LinkSink) -> Self {
        let card = params.sound.clone();
        let air = Air::join(params.sound.place());
        let program = params.program.clone();
        let start = move || Process::start(program.as_ref()?).map_err(|e| e.to_string());
        let open = move || Card::open(&card, SAMPLE_RATE);
        Self::open_with(params, startup, sink, air, REOPEN_INTERVAL, start, open)
    }

    fn open_with<S: Sound + 'static>(
        params: AddonParams,
        startup: Startup,
        sink: LinkSink,
        air: Air,
        pause: Duration,
        mut start: impl FnMut() -> Result<Process, String> + Send + 'static,
        mut open: impl FnMut() -> Result<S, OpenError> + Send + 'static,
    ) -> Self {
        let run = move |(sink, startup): (LinkSink, Startup), rx, flags: Arc<StopFlags>| {
            for link in &startup.restored {
                let (handle, reason) = (link.handle, Reason::LinkFailure);
                sink.send(LinkEvent::Disconnected { handle, reason, path: None });
            }
            let mut bridge = Bridge::new(params, &startup, sink, air);
            while !flags.stopped() {
                bridge.sink.status(DeviceStatus::Init, Detail::Text(bridge.status_text()));
                let failed = |port: String, error| Detail::OpenFailed { port, error };
                let cause = if bridge.process.is_none()
                    && let Err(e) = start().and_then(|p| bridge.greet(p, &flags))
                {
                    bridge.program_gone();
                    failed(bridge.params.name.clone(), e)
                } else {
                    match open() {
                        Ok(mut sound) => {
                            bridge.opened(&sound);
                            let Err(lost) = bridge.run(&mut sound, &rx, &flags) else { break };
                            // (the transmitter goes off here)
                            drop(sound);
                            bridge.silent();
                            match lost {
                                Lost::Sound(e) => {
                                    bridge.tell(ToAddon::Closed);
                                    failed(bridge.status_text(), e)
                                }
                                Lost::Program(e) => {
                                    bridge.program_gone();
                                    failed(bridge.params.name.clone(), e)
                                }
                            }
                        }
                        Err(e) if e.retry() => Detail::from(&e),
                        Err(e) => {
                            bridge.sink.status(DeviceStatus::Error, Detail::from(&e));
                            break;
                        }
                    }
                };
                bridge.sink.status(DeviceStatus::Error, Detail::Reopening(Box::new(cause)));
                if !bridge.wait(&rx, &flags, pause) {
                    break;
                }
            }
            bridge.program_gone();
            bridge.sink.device(DeviceEvent::Closed);
        };
        let failed = |(sink, _): (LinkSink, Startup), e: std::io::Error| {
            sink.status(DeviceStatus::Error, crate::not_started("addon", &e));
            sink.device(DeviceEvent::Closed);
        };
        AddonDevice(Handle::spawn("addon".to_string(), (sink, startup), run, failed))
    }

    /// How long [`LinkDevice::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl LinkDevice for AddonDevice {
    fn command(&self, command: LinkCommand) -> bool {
        self.0.send(command)
    }

    /// A link cannot be kept: the other side would hear nothing any more.
    fn close(&mut self, _keep_links: bool) {
        self.0.close(false);
    }
}
