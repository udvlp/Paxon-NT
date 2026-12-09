//! The poll loop of a hostmode TNC.
//!
//! Hostmode is strictly one command, one answer, so the loop is written as a sequence of
//! transactions over a [`Port`] (the serial port, or a fake TNC in the tests); the framing in
//! [`super::frame`] and the texts in [`super::text`] have no I/O. A round of the loop:
//! - poll the channels with "G" (extended hostmode: only those "G" on channel 255 names) and
//!   hand on link status messages, data and monitored frames; every 51st round ("full check")
//!   compare the links with what "C" says on each channel,
//! - for every link: "L" (link status), every 333 ms "O" and "F", and send queued data while
//!   the TNC has buffers ("@B"),
//! - up to three commands from paxcore,
//! - wait 50 ms.
//!
//! An answer that does not come, or comes on the wrong channel, and a command the port does not
//! take start a resync: single bytes until the TNC answers, then back into hostmode ("JHOST1").
//! As in Paxon a failed write or read is resynced; only the end of the stream (the other end of
//! a pipe has gone) ends the device.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::frame::{self, MAX_DATA, POLL_CHANNEL, Read, Response, ResponseReader};
use super::text::{self, LinkMessage, starts_text};
use super::{
    ConnectError, DiscLevel, FrameType, HostmodeCommand, HostmodeEvent, HostmodeParams,
    HostmodeSink, LinkStatus, MonitorFrame, RadioPort, Reason, Refusal, Startup, interleave_calls,
    monitor, to_latin1,
};
use crate::shutdown::{CloseLimits, Progress, join_bounded};
use crate::{DeviceEvent, DeviceStatus, StreamError};

/// The byte stream to the TNC.
pub trait Port: Send {
    fn write(&mut self, data: &[u8]) -> Result<(), StreamError>;
    /// What arrives within `timeout`; empty when nothing did.
    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, StreamError>;
    /// Discards what has been received and not read yet.
    fn purge(&mut self);
}

/// Times of the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Longest wait for the next byte of an answer.
    pub answer: Duration,
    /// The same while resyncing.
    pub resync: Duration,
    /// Pause between two rounds.
    pub poll: Duration,
    /// Pause before a resync starts (half of it after the TNC has answered).
    pub resync_pause: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            answer: Duration::from_millis(550),
            resync: Duration::from_millis(55),
            poll: Duration::from_millis(50),
            resync_pause: Duration::from_millis(200),
        }
    }
}

/// Set by the owner of the thread to end the loop; the thread reports the progress of its
/// teardown back ([`Progress`]).
#[derive(Debug, Default)]
pub struct StopFlags {
    stop: AtomicBool,
    keep_links: AtomicBool,
    progress: Progress,
}

impl StopFlags {
    pub fn stop(&self, keep_links: bool) {
        self.keep_links.store(keep_links, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn keep_links(&self) -> bool {
        self.keep_links.load(Ordering::SeqCst)
    }

    /// Stops the thread and waits for it within `limits`; false when it was left running.
    pub fn stop_and_join(
        &self,
        thread: JoinHandle<()>,
        keep_links: bool,
        limits: CloseLimits,
    ) -> bool {
        self.stop(keep_links);
        join_bounded(thread, &self.progress, limits)
    }

    /// A step of the teardown is done.
    pub fn alive(&self) {
        self.progress.alive();
    }

    /// The owner has stopped waiting: skip the rest of the teardown.
    pub fn abandoned(&self) -> bool {
        self.progress.abandoned()
    }
}

/// Why the loop ends.
enum Halt {
    Stopped,
    /// The stream from the port has ended.
    Failed(StreamError),
}

type Res<T> = Result<T, Halt>;

/// The longest path or call in a command ("C255:" or "I " in front).
const MAX_ARGUMENT: usize = MAX_DATA - 5;
/// Rounds between two full checks.
const FULL_CHECK_ROUNDS: i32 = 50;
const STATE_CHECK: Duration = Duration::from_millis(333);

/// A link on a TNC channel.
#[derive(Debug, Clone)]
struct Link {
    /// As entered (outgoing) or as the TNC reported it.
    path: String,
    outgoing: bool,
    connected: bool,
    queue: VecDeque<Vec<u8>>,
    idle_reported: bool,
    status: Option<LinkStatus>,
}

impl Link {
    fn new(path: &str, outgoing: bool, connected: bool) -> Self {
        Link {
            path: path.to_string(),
            outgoing,
            connected,
            queue: VecDeque::new(),
            idle_reported: false,
            status: None,
        }
    }
}

/// The device thread's state once the port is open.
pub struct Host<P: Port> {
    port: P,
    sink: HostmodeSink,
    commands: Receiver<HostmodeCommand>,
    flags: Arc<StopFlags>,
    timeouts: Timeouts,
    read_timeout: Duration,
    rx: VecDeque<u8>,
    inbox: VecDeque<HostmodeCommand>,

    params: HostmodeParams,
    links: BTreeMap<u8, Link>,
    /// Channels whose link was killed or refused while the TNC may still have it: not taken
    /// over as a new link until the TNC reports it gone.
    kill_pending: [bool; 256],
    monitor: u32,
    monitor_frame: MonitorFrame,
    monitor_ok: bool,
    own_calls: Vec<String>,
    restored: Vec<super::RestoredLink>,

    device_name: String,
    channel_count: u8,
    extended: bool,
    millisec: bool,
    pactor: Option<u8>,
    full_check_count: i32,
    resync_count: u32,
    init_pending: bool,
    /// The read error last reported to the debug log, until a read succeeds.
    read_error: Option<String>,
}

impl<P: Port> Host<P> {
    pub fn new(
        port: P,
        params: HostmodeParams,
        startup: Startup,
        sink: HostmodeSink,
        commands: Receiver<HostmodeCommand>,
        flags: Arc<StopFlags>,
        timeouts: Timeouts,
    ) -> Self {
        Host {
            port,
            sink,
            commands,
            flags,
            timeouts,
            read_timeout: timeouts.answer,
            rx: VecDeque::new(),
            inbox: VecDeque::new(),
            params,
            links: BTreeMap::new(),
            kill_pending: [false; 256],
            monitor: startup.monitor,
            monitor_frame: MonitorFrame::default(),
            monitor_ok: false,
            own_calls: interleave_calls(&startup.own_calls),
            restored: startup.restored,
            device_name: "Hostmode".to_string(),
            channel_count: 0,
            extended: false,
            millisec: false,
            pactor: None,
            full_check_count: 0,
            resync_count: 0,
            init_pending: false,
            read_error: None,
        }
    }

    /// Runs until stopped or the port fails; afterwards the links are disconnected (or kept)
    /// and the TNC is put back into terminal mode. Returns the sink for the last event.
    pub fn run(mut self) -> HostmodeSink {
        for r in std::mem::take(&mut self.restored) {
            match u8::try_from(r.handle) {
                Ok(ch) => {
                    self.links.insert(ch, Link::new(&r.path, true, true));
                }
                Err(_) => self.event(HostmodeEvent::Disconnected {
                    handle: r.handle,
                    reason: Reason::LinkFailure,
                    path: None,
                }),
            }
        }
        match self.main() {
            Err(Halt::Failed(e)) => {
                self.debug(format!("Abbruch: {e}"));
                self.sink.status(DeviceStatus::Error, e.to_string());
                for ch in self.links.keys().copied().collect::<Vec<_>>() {
                    self.remove_link(ch, Reason::LinkFailure, None);
                }
            }
            Ok(()) | Err(Halt::Stopped) => {
                if self.drop_links().is_ok() {
                    self.deinit();
                }
            }
        }
        self.sink
    }

    // --- events

    fn event(&self, e: HostmodeEvent) {
        self.sink.send(e);
    }

    fn debug(&self, text: impl Into<String>) {
        self.sink.debug(text);
    }

    fn status_init(&self, text: impl Into<String>) {
        self.sink.status(DeviceStatus::Init, text);
    }

    /// Reports the device as ready, with the number of resyncs if any.
    fn status_ready(&self) {
        let text = if self.resync_count == 0 {
            String::new()
        } else {
            i18n::tr!(i18n::hostmode::ERROR_COUNT, self.resync_count)
        };
        self.sink.status(DeviceStatus::Ready, text);
    }

    fn stopped(&self) -> bool {
        self.flags.stopped()
    }

    fn radio_id(&self, suffix: &str) -> String {
        format!("HM{}{suffix}", self.params.device_id())
    }

    // --- bytes

    /// Writes `data`; false when the port refused it. As in Paxon a failed write does not end
    /// the device: the command counts as unanswered and the caller resyncs.
    fn write(&mut self, data: &[u8]) -> bool {
        match self.port.write(data) {
            Ok(()) => true,
            Err(e) => {
                self.debug(format!("FEHLER: {e}"));
                false
            }
        }
    }

    /// The next byte; None when none came in time. As in Paxon a failed read counts as no
    /// answer (the caller resyncs). Only the end of the stream ends the device: Paxon read
    /// from COM ports only, where a read never reports the end, while the other end of a pipe
    /// that has gone does not come back.
    fn read_byte(&mut self) -> Res<Option<u8>> {
        if let Some(b) = self.rx.pop_front() {
            return Ok(Some(b));
        }
        match self.port.read(self.read_timeout) {
            Ok(got) => {
                self.read_error = None;
                self.rx.extend(got);
                Ok(self.rx.pop_front())
            }
            Err(StreamError::Closed) => Err(Halt::Failed(StreamError::Closed)),
            Err(e) => {
                // once per error, not for each byte of a resync round
                let text = e.to_string();
                if self.read_error.as_ref() != Some(&text) {
                    self.debug(format!("FEHLER: {text}"));
                    self.read_error = Some(text);
                }
                Ok(None)
            }
        }
    }

    fn purge(&mut self) {
        self.rx.clear();
        self.port.purge();
    }

    fn pause(&self, d: Duration) {
        thread::sleep(d);
    }

    // --- commands to the TNC

    /// One command (or data frame) and its answer; None when the answer is missing or wrong
    /// No data: success without asking the TNC.
    fn transact(&mut self, ch: u8, command: bool, data: &[u8]) -> Res<Option<Response>> {
        let data = &data[..data.len().min(MAX_DATA)];
        let Some(wire) = frame::encode(ch, command, data) else {
            return Ok(Some(Response::ok(ch)));
        };
        if !self.write(&wire) {
            return Ok(None);
        }
        let mut reader = ResponseReader::new(ch);
        loop {
            let Some(b) = self.read_byte()? else {
                self.debug(format!("FEHLER: keine Antwort auf Kanal {ch}"));
                return Ok(None);
            };
            match reader.push(b) {
                Read::More => {}
                Read::Done(r) => return Ok(Some(r)),
                Read::Bad(e) => {
                    self.debug(format!("FEHLER: {e}"));
                    return Ok(None);
                }
            }
        }
    }

    /// A transaction, resyncing until it succeeds.
    fn request(&mut self, ch: u8, command: bool, data: &[u8]) -> Res<Response> {
        loop {
            if let Some(r) = self.transact(ch, command, data)? {
                return Ok(r);
            }
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            self.resync()?;
        }
    }

    fn cmd(&mut self, ch: u8, text: &str) -> Res<Response> {
        self.request(ch, true, &to_latin1(text))
    }

    /// Whether the TNC is in hostmode: an invalid command must give an error answer on channel 1.
    fn is_in_hostmode(&mut self) -> Res<bool> {
        if !self.write(&[1; 5]) {
            return Ok(false);
        }
        let mut seen = 0;
        loop {
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            match self.read_byte()? {
                None => break,
                Some(1) => seen = 1,
                Some(2) if seen == 1 => {
                    seen = 2;
                    break;
                }
                Some(_) => {}
            }
        }
        if seen != 2 {
            return Ok(false);
        }
        loop {
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            if matches!(self.read_byte()?, None | Some(0)) {
                return Ok(true);
            }
        }
    }

    /// Puts the TNC into hostmode unless it is already there.
    ///
    /// After a resync nothing else is set again, as in Paxon (`THostmodeDevice.Resync` and
    /// `SwitchToHostmode` only force the next full check of the links): a TNC that was
    /// switched off and on has lost its calls (`I`), channel count (`Y`), monitor mode (`M`)
    /// and the init commands until the device is started again.
    fn switch_to_hostmode(&mut self) -> Res<bool> {
        let mut ok = self.is_in_hostmode()?;
        if !ok {
            for _ in 0..3 {
                if self.stopped() {
                    break;
                }
                // a refused write goes straight on to the next try, as in Paxon
                if !self.write(b"\x11\x18\x1bJHOST1\r") {
                    continue;
                }
                ok = self.is_in_hostmode()?;
                if ok {
                    break;
                }
                self.write(b"\r");
                self.pause(self.timeouts.resync_pause / 2);
            }
        }
        if ok {
            self.full_check_count = -1;
        }
        Ok(ok)
    }

    /// `Resync`: single bytes until the TNC answers, then back into hostmode.
    fn resync(&mut self) -> Res<()> {
        use i18n::hostmode as H;
        let prefix = i18n::tr!(H::STATUS_PREFIX);
        self.debug("Resync: Start...");
        self.resync_count += 1;
        self.read_timeout = self.timeouts.resync;
        loop {
            if self.stopped() {
                self.read_timeout = self.timeouts.answer;
                return Err(Halt::Stopped);
            }
            self.status_init(format!("{prefix}{}", i18n::tr!(H::START)));
            self.pause(self.timeouts.resync_pause);
            self.purge();
            for n in 0..=263 {
                if self.stopped() {
                    break;
                }
                self.status_init(format!("{prefix}{n}"));
                // a refused byte is not answered; the round goes on (and the next one starts
                // after the pause above)
                if self.write(&[1]) && self.read_byte()?.is_some() {
                    self.status_init(format!("{prefix}{}", i18n::tr!(H::RECEIVING)));
                    self.pause(self.timeouts.resync_pause / 2);
                    break;
                }
            }
            if !self.stopped() {
                self.status_init(format!("{prefix}{}", i18n::tr!(H::SWITCHING_TO_HOSTMODE)));
                if self.switch_to_hostmode()? {
                    break;
                }
            }
        }
        self.read_timeout = self.timeouts.answer;
        self.status_ready();
        self.debug("Resync: Ende.");
        Ok(())
    }

    // --- start

    fn main(&mut self) -> Res<()> {
        if self.is_in_hostmode()? {
            self.debug("TNC war bereits im Hostmode.");
        } else {
            self.debug("TNC war im Terminalmode.");
            while !self.switch_to_hostmode()? {
                self.resync()?;
            }
        }

        self.status_init(i18n::tr!(i18n::hostmode::IS_IN_HOSTMODE_SEND_INIT));
        let version = self.cmd(0, "V")?.text();
        let fw = text::firmware(&version);
        self.device_name = fw.name.to_string();
        self.millisec = fw.millisec;
        let ports = self.find_ports(fw.ptc)?;

        let g = self.cmd(POLL_CHANNEL, "G")?;
        self.extended = g.code == frame::MESSAGE;
        self.debug(if self.extended { "Extended Hostmode." } else { "Standard Hostmode." });

        self.debug("Initialisiere TNC...");
        self.init_pending = true;
        self.set_monitor()?;
        self.channel_count = self.set_own_callsigns(true)?;
        self.debug(format!("TNC hat {} Kanäle.", self.channel_count));

        self.sink.device(DeviceEvent::Opened {
            radio_name: self.device_name.clone(),
            radio_id: self.radio_id(""),
        });
        self.event(HostmodeEvent::Info {
            device_name: self.device_name.clone(),
            version,
            ports,
            pactor_channel: self.pactor.map(u16::from),
        });
        self.status_ready();

        self.full_check_count = 0;
        let mut last_state = Instant::now();
        loop {
            if self.stopped() {
                return Err(Halt::Stopped);
            }
            let full = self.full_check_count <= 0 || self.full_check_count > FULL_CHECK_ROUNDS;
            if full {
                self.full_check_count = 1;
            } else {
                self.full_check_count += 1;
            }

            let channels: Vec<u8> = if self.extended {
                if full {
                    (1..=self.channel_count).collect()
                } else {
                    let r = self.cmd(POLL_CHANNEL, "G")?;
                    if r.code == frame::MESSAGE {
                        // channel + 1 each
                        r.data.iter().filter(|&&b| b > 0).map(|&b| b - 1).collect()
                    } else {
                        Vec::new()
                    }
                }
            } else {
                (0..=self.channel_count).collect()
            };
            for ch in channels {
                self.poll_channel(ch, full)?;
            }

            let state_check = last_state.elapsed() > STATE_CHECK;
            if state_check {
                last_state = Instant::now();
            }
            for ch in 0..=self.channel_count {
                if self.links.contains_key(&ch) {
                    self.service_link(ch, state_check)?;
                }
            }

            self.process_commands()?;
            self.wait();
        }
    }

    /// The radio ports: PTC ports ("%P"), TNC3 ports ("#PORT"), or one.
    fn find_ports(&mut self, ptc: bool) -> Res<Vec<RadioPort>> {
        let mut ports: [Option<RadioPort>; 8] = Default::default();
        let mut found = false;
        self.pactor = None;
        if ptc {
            let r = self.cmd(0, "%P9")?;
            if r.code == frame::ERROR && starts_text(&r.text(), "INVALID") {
                self.debug("Gerätetyp: PTC-II oder PTC-IIpro");
                for (n, slot) in ports.iter_mut().enumerate().take(5) {
                    let r = self.cmd(0, &format!("%P{}", n + 1))?;
                    if r.code != frame::OK {
                        break;
                    }
                    if let Some(s) = self.ptc_port_name()? {
                        *slot = Some(RadioPort {
                            name: format!("{} {s}", self.device_name),
                            handle: n as i32 + 1,
                            id: self.radio_id(&(n + 1).to_string()),
                        });
                        found = true;
                    }
                }
            } else {
                self.debug("Gerätetyp: PTC-IIe");
                self.device_name = "PTC-IIe".to_string();
                let s = self.ptc_port_name()?.unwrap_or_default();
                ports[0] = Some(RadioPort {
                    name: format!("{} {s}", self.device_name),
                    handle: -1,
                    id: self.radio_id("0"),
                });
                found = true;
            }
            for j in 1..=250u8 {
                let r = self.cmd(j, "%T")?;
                if r.code == frame::MESSAGE {
                    self.pactor = Some(j);
                    break;
                } else if r.code != frame::OK {
                    break;
                }
            }
            if self.pactor.is_some() {
                ports[7] = Some(RadioPort {
                    name: format!("{} PACTOR", self.device_name),
                    handle: 255,
                    id: self.radio_id("255"),
                });
            }
        } else {
            for j in 0..5 {
                let n = (j + 1) % 5;
                let r = self.cmd(0, &format!("#PORT{n}"))?;
                if r.code <= frame::MESSAGE {
                    let s = if n == 0 { "intern".to_string() } else { format!("Port {n}") };
                    ports[n] = Some(RadioPort {
                        name: format!("{} {s}", self.device_name),
                        handle: n as i32,
                        id: self.radio_id(&n.to_string()),
                    });
                    found = true;
                }
            }
        }
        if !found {
            ports[0] = Some(RadioPort {
                name: self.device_name.clone(),
                handle: -1,
                id: self.radio_id(""),
            });
        }
        self.debug(format!("Pactor-Channel: {:?}", self.pactor));
        Ok(ports.into_iter().flatten().collect())
    }

    /// `PTCPortName`
    fn ptc_port_name(&mut self) -> Res<Option<String>> {
        Ok(text::ptc_port_name(&self.cmd(0, "%B")?.text()))
    }

    /// Sets the monitor of the TNC from the monitor flags.
    fn set_monitor(&mut self) -> Res<()> {
        let m = self.monitor;
        let s = if m & monitor::ENABLED != 0 {
            if self.transact(0, true, b"M-")?.is_none() {
                self.resync()?;
            }
            let mut s = "M".to_string();
            if m & monitor::INFORMATION != 0 {
                s.push('I');
            }
            if m & monitor::UNPROTO != 0 {
                s.push('U');
            }
            if m & monitor::STATUS != 0 {
                s.push('S');
            }
            s
        } else {
            "MN".to_string()
        };
        self.debug(format!("SetMonitor {s}"));
        if self.transact(0, true, s.as_bytes())?.is_none() {
            self.resync()?;
        }
        Ok(())
    }

    /// The own calls on the channels ("I call"), in turn; with `all` over
    /// all channels from 0 and "Y" with the number of channels. Returns that number (`all`).
    fn set_own_callsigns(&mut self, all: bool) -> Res<u8> {
        let calls = self.own_calls.clone();
        let c = calls.len();
        let mut k: i32;
        if c > 0 {
            k = if all { 0 } else { 1 };
            let mut more = true;
            loop {
                let mut n = 0;
                while n < c {
                    let s = &calls[n];
                    while more {
                        // 255 is the poll channel, and "G" there lists channel + 1 in a byte
                        if k > 254 {
                            k = 254;
                            more = false;
                            break;
                        }
                        let r = self.cmd(k as u8, &format!("I{s}"))?;
                        if r.code == frame::OK {
                            k += 1;
                            break;
                        }
                        // the error text differs between firmwares: plain "I" fails only on an
                        // invalid channel
                        let j = if starts_text(&r.text(), "INVALID CHANNEL") {
                            frame::ERROR
                        } else {
                            self.cmd(k as u8, "I")?.code
                        };
                        if j == frame::ERROR {
                            k -= 1;
                            more = false;
                            break;
                        }
                        k += 1;
                    }
                    if !more {
                        break;
                    }
                    if k > 1 {
                        n += 1;
                    }
                }
                if !all || !more {
                    break;
                }
            }
            if let Some(p) = self.pactor {
                self.cmd(p, &format!("I{}", calls[0]))?;
            }
        } else if all {
            k = 1;
            while k < 256 {
                let r = self.cmd(k as u8, "I")?;
                if r.code == frame::ERROR || starts_text(&r.text(), "INVALID CHANNEL") {
                    k -= 1;
                    break;
                }
                k += 1;
            }
            k = k.min(254);
        } else {
            k = 0;
        }
        if !all {
            return Ok(0);
        }
        let k = k.clamp(0, 254) as u8;
        let y = if c == 0 { 0 } else { k };
        self.cmd(0, &format!("Y{y}"))?;
        Ok(k)
    }

    // --- polling

    /// "G" on a channel until it has nothing more.
    fn poll_channel(&mut self, ch: u8, full: bool) -> Res<()> {
        if ch > self.channel_count {
            for _ in 0..7 {
                if self.transact(ch, true, b"G")?.is_none() {
                    self.resync()?;
                    break;
                }
            }
            return Ok(());
        }
        let mut full_ch = full && ch != 0;
        let connected_to =
            if full_ch { self.command_c(ch)?.unwrap_or_default() } else { String::new() };
        let polls = if ch == 0 { 20 } else { 7 };
        for _ in 0..polls {
            let Some(r) = self.transact(ch, true, b"G")? else {
                self.debug(format!("Fehler beim Abfragen von Kanal {ch} (1)"));
                self.resync()?;
                continue;
            };
            match r.code {
                frame::OK => {
                    if full_ch {
                        self.full_check(ch, &connected_to)?;
                    }
                    if let Some(l) = self.links.get_mut(&ch)
                        && !l.idle_reported
                    {
                        l.idle_reported = true;
                        self.event(HostmodeEvent::ReceiveIdle { handle: ch.into() });
                    }
                    break;
                }
                frame::LINK_STATUS => {
                    full_ch = false;
                    if r.data.is_empty() {
                        self.resync()?;
                        break;
                    }
                    self.link_status(ch, &r.text())?;
                }
                frame::MONITOR_HEADER => {
                    if self.monitor & monitor::STATUS != 0
                        && text::monitor_header(&r.text(), &mut self.monitor_frame)
                    {
                        self.monitor_body(Vec::new());
                    }
                }
                frame::MONITOR_HEADER_DATA => {
                    if self.monitor & monitor::ENABLED != 0 {
                        self.monitor_ok = text::monitor_header(&r.text(), &mut self.monitor_frame);
                        match self.monitor_frame.kind {
                            FrameType::I => {
                                if self.monitor & monitor::INFORMATION != 0 {
                                    if self.monitor & monitor::INFORMATION_CONTENT == 0 {
                                        self.monitor_body(Vec::new());
                                        self.monitor_ok = false;
                                    }
                                } else {
                                    self.monitor_ok = false;
                                }
                            }
                            FrameType::Ui if self.monitor & monitor::UNPROTO == 0 => {
                                self.monitor_ok = false;
                            }
                            _ => {}
                        }
                    }
                }
                frame::MONITOR_DATA => {
                    if self.monitor & monitor::ENABLED != 0 && self.monitor_ok {
                        self.monitor_body(r.data);
                        self.monitor_ok = false;
                    }
                }
                frame::DATA => {
                    full_ch = false;
                    self.data(ch, r.data)?;
                }
                _ => {
                    self.debug(format!("Fehler beim Abfragen von Kanal {ch} (2)"));
                    self.resync()?;
                }
            }
        }
        Ok(())
    }

    fn monitor_body(&mut self, text: Vec<u8>) {
        let mut f = self.monitor_frame.clone();
        f.text = text;
        self.event(HostmodeEvent::Monitor(f));
    }

    /// "C" without arguments: the path of the link on `ch`.
    fn command_c(&mut self, ch: u8) -> Res<Option<String>> {
        let r = self.cmd(ch, "C")?;
        if r.code != frame::MESSAGE {
            return Ok(None);
        }
        Ok(text::command_c_path(&r.text()))
    }

    /// The links compared with what the TNC has.
    fn full_check(&mut self, ch: u8, connected_to: &str) -> Res<()> {
        if let Some(l) = self.links.get(&ch) {
            if !text::same_path(&l.path, connected_to) {
                self.debug(format!(
                    "FULLCHECK: Kanal {ch}: TNC {connected_to:?}, Paxon {:?}",
                    l.path
                ));
                self.remove_link(ch, Reason::LinkFailure, None);
                self.set_own_callsigns(false)?;
            }
        } else {
            // a link we killed is not taken over again before it is gone
            if connected_to.is_empty() {
                self.kill_pending[ch as usize] = false;
            } else if !self.kill_pending[ch as usize] {
                self.debug(format!("FULLCHECK: Verbindung aufgetaucht: {connected_to}"));
                self.connection_established(ch, connected_to, false)?;
            }
        }
        Ok(())
    }

    /// A link status message (code 3).
    fn link_status(&mut self, ch: u8, msg: &str) -> Res<()> {
        self.debug(format!("Verbindungsstatus: {msg}"));
        let Some((m, rest)) = text::link_message(msg) else {
            return Ok(());
        };
        // any link status ends (or replaces) a link we killed
        self.kill_pending[ch as usize] = false;
        let has = self.links.contains_key(&ch);
        match m {
            LinkMessage::Busy if has => {
                self.remove_link(ch, Reason::Busy, None);
                self.set_own_callsigns(false)?;
            }
            LinkMessage::Connected => {
                let mut u = text::connect_path(&rest);
                if u.is_empty() {
                    u = if self.pactor == Some(ch) { "PactorMonitor" } else { "???" }.to_string();
                }
                self.connection_established(ch, &u, true)?;
            }
            LinkMessage::LinkResetFm | LinkMessage::LinkResetTo if has => {
                self.remove_link(ch, Reason::Normal, None);
                self.connection_established(ch, &text::connect_path(&rest), true)?;
            }
            LinkMessage::Disconnected if has => {
                self.remove_link(ch, Reason::Normal, Some(text::connect_path(&rest)));
                self.set_own_callsigns(false)?;
            }
            LinkMessage::LinkFailure if has => {
                self.remove_link(ch, Reason::LinkFailure, None);
                self.set_own_callsigns(false)?;
            }
            LinkMessage::FrameReject if has => {
                self.event(HostmodeEvent::FrameReject { handle: ch.into(), text: rest });
            }
            _ => {}
        }
        Ok(())
    }

    /// Data of a link (code 7).
    fn data(&mut self, ch: u8, data: Vec<u8>) -> Res<()> {
        if !self.links.get(&ch).is_some_and(|l| l.connected) {
            self.debug("WARNUNG: AX25-Daten ohne Verbindung");
            // take a link over only when the TNC names the other station: after a kill there
            // would be a link with an empty call that never ends
            if let Some(p) = self.command_c(ch)?
                && !p.is_empty()
                && !self.kill_pending[ch as usize]
            {
                self.connection_established(ch, &p, false)?;
            }
        }
        if self.links.contains_key(&ch) {
            self.event(HostmodeEvent::Data { handle: ch.into(), data });
        } else {
            self.debug("AX25-Daten ohne Verbindung verworfen");
        }
        Ok(())
    }

    /// An outgoing link is up, or a new one has appeared.
    fn connection_established(&mut self, ch: u8, path: &str, connect_text: bool) -> Res<()> {
        if let Some(l) = self.links.get_mut(&ch) {
            l.connected = true;
            self.event(HostmodeEvent::Connected { handle: ch.into(), path: path.to_string() });
        } else {
            let my_call = self.cmd(ch, "I")?.text();
            self.links.insert(ch, Link::new(path, false, true));
            self.event(HostmodeEvent::Incoming {
                handle: ch.into(),
                path: path.to_string(),
                my_call,
                connect_text,
            });
        }
        self.set_own_callsigns(false)?;
        Ok(())
    }

    fn remove_link(&mut self, ch: u8, reason: Reason, path: Option<String>) {
        if self.links.remove(&ch).is_some() {
            self.event(HostmodeEvent::Disconnected { handle: ch.into(), reason, path });
        }
    }

    /// "L" on a link channel.
    fn tnc_status(&mut self, ch: u8) -> Res<Option<[u32; 6]>> {
        let r = self.cmd(ch, "L")?;
        if r.code != frame::MESSAGE {
            return Ok(None);
        }
        Ok(text::tnc_status(&r.text()))
    }

    /// The number in an answer, if it is one.
    fn number(&mut self, ch: u8, command: &[u8]) -> Res<Option<u32>> {
        match self.transact(ch, true, command)? {
            None => {
                self.resync()?;
                Ok(None)
            }
            Some(r) if r.code == frame::MESSAGE => Ok(r.text().trim().parse().ok()),
            Some(_) => Ok(None),
        }
    }

    /// Link status and sending for a link.
    fn service_link(&mut self, ch: u8, state_check: bool) -> Res<()> {
        // no valid status (error answer): skip the link this round
        let Some(st) = self.tnc_status(ch)? else {
            return Ok(());
        };
        let Some(prev) = self.links.get(&ch).map(|l| l.status) else {
            return Ok(());
        };
        let mut max_frame = prev.and_then(|s| s.max_frame);
        let mut frack = prev.and_then(|s| s.frack);
        if state_check {
            if let Some(q) = self.number(ch, b"O")? {
                max_frame = Some(q);
            }
            if let Some(q) = self.number(ch, b"F")? {
                frack = Some(text::frack_seconds(q, self.millisec));
            }
        }
        let Some(l) = self.links.get_mut(&ch) else {
            return Ok(());
        };
        let state = st[5].min(255) as u8;
        let status = LinkStatus {
            state,
            ax25_state: super::state_bits(state),
            unack: (text::tnc_frames(&st) as usize).saturating_add(l.queue.len()),
            tries: st[4],
            max_frame,
            frack,
            disconnecting: false,
        };
        let queued = !l.queue.is_empty();
        if l.status != Some(status) {
            l.status = Some(status);
            self.event(HostmodeEvent::LinkStatus { handle: ch.into(), status });
        }

        // ask for free buffers only when there is something to send: every command is a
        // round trip over the port
        if st[0] == 0 && st[1] < 7 && queued {
            let r = self.cmd(ch, "@B")?;
            let free: i64 = r.text().trim().parse().unwrap_or(-1);
            if r.code == frame::MESSAGE && free > 300 {
                let mut room = 14 - i64::from(text::tnc_frames(&st));
                while room > 0 {
                    let Some(data) = self.links.get(&ch).and_then(|l| l.queue.front().cloned())
                    else {
                        break;
                    };
                    let r = self.request(ch, false, &data)?;
                    if r.code != frame::OK {
                        self.debug(format!("Senden: Fehler = {}", r.text()));
                        break;
                    }
                    if let Some(l) = self.links.get_mut(&ch) {
                        l.queue.pop_front();
                    }
                    room -= 1;
                }
            }
        }
        Ok(())
    }

    // --- commands from paxcore

    /// Waits for the next round; a command arriving meanwhile ends the wait.
    fn wait(&mut self) {
        match self.commands.recv_timeout(self.timeouts.poll) {
            Ok(c) => self.inbox.push_back(c),
            Err(RecvTimeoutError::Timeout) => {}
            // the owner has gone without closing
            Err(RecvTimeoutError::Disconnected) => self.flags.stop(false),
        }
    }

    /// Up to three commands per round.
    fn process_commands(&mut self) -> Res<()> {
        while let Ok(c) = self.commands.try_recv() {
            self.inbox.push_back(c);
        }
        let mut m = 0;
        if self.init_pending {
            self.init_pending = false;
            self.send_init()?;
            m += 1;
        }
        while m < 3 {
            let Some(c) = self.inbox.pop_front() else {
                break;
            };
            self.handle(c)?;
            m += 1;
        }
        Ok(())
    }

    fn handle(&mut self, c: HostmodeCommand) -> Res<()> {
        match c {
            HostmodeCommand::Connect { .. } => self.connect(c)?,
            HostmodeCommand::Accept { handle } => {
                // the TNC has the link already
                self.debug(format!("Verbindung auf Kanal {handle} angenommen"));
            }
            HostmodeCommand::Refuse { handle, how } => {
                let Ok(ch) = u8::try_from(handle) else {
                    return Ok(());
                };
                if self.links.get(&ch).is_some_and(|l| !l.outgoing) {
                    self.links.remove(&ch);
                    self.kill_pending[ch as usize] = true;
                    match how {
                        Refusal::Busy { text } => {
                            self.debug(format!("Verbindungswunsch auf Kanal {ch} abgelehnt."));
                            for chunk in text.chunks(MAX_DATA) {
                                self.request(ch, false, chunk)?;
                            }
                            self.cmd(ch, "D")?;
                        }
                        Refusal::Ignore => {
                            self.debug(format!("Verbindungswunsch auf Kanal {ch} ignoriert."));
                            for _ in 0..4 {
                                self.cmd(ch, "D")?;
                            }
                        }
                    }
                }
            }
            HostmodeCommand::Disconnect { handle, level } => {
                let Ok(ch) = u8::try_from(handle) else {
                    return Ok(());
                };
                let r = self.cmd(ch, "D")?;
                if !r.data.is_empty() {
                    self.debug(format!("Disconnect fehlgeschlagen ({})", r.text()));
                }
                if level == DiscLevel::Kill && self.links.contains_key(&ch) {
                    // until the TNC reports the link gone, polling must not take it over
                    self.remove_link(ch, Reason::Normal, None);
                    self.kill_pending[ch as usize] = true;
                }
            }
            HostmodeCommand::Send { handle, data } => {
                match u8::try_from(handle).ok().and_then(|ch| self.links.get_mut(&ch)) {
                    Some(l) => l.queue.extend(data.chunks(MAX_DATA).map(<[u8]>::to_vec)),
                    None => self.debug(format!("Daten für Kanal {handle} ohne Verbindung")),
                }
            }
            HostmodeCommand::SendUi { port, dest, my_call, text } => {
                if my_call.len() > MAX_ARGUMENT || dest.len() > MAX_ARGUMENT || text.is_empty() {
                    self.debug("UI: Ziel oder Rufzeichen zu lang");
                    return Ok(());
                }
                let mut v = if port >= 0 { format!("{port}:") } else { String::new() };
                v.push_str(&dest);
                self.debug(format!("UI {v}"));
                self.cmd(0, &format!("I{my_call}"))?;
                self.cmd(0, &format!("C{v}"))?;
                for chunk in text.chunks(MAX_DATA) {
                    self.request(0, false, chunk)?;
                }
            }
            HostmodeCommand::OwnCalls(calls) => {
                self.own_calls = interleave_calls(&calls);
                self.set_own_callsigns(true)?;
            }
            HostmodeCommand::Monitor(m) => {
                if m != self.monitor {
                    self.monitor = m;
                    self.set_monitor()?;
                }
            }
            HostmodeCommand::InitCommands(lines) => {
                self.params.init = lines;
                self.send_init()?;
            }
            HostmodeCommand::DeinitCommands(lines) => self.params.deinit = lines,
            HostmodeCommand::PactorBreakIn { handle } => {
                self.pactor_command(handle, "%I", "Pactor BreakIn")?
            }
            HostmodeCommand::PactorChangeOver { handle } => {
                self.pactor_command(handle, "%O", "Pactor ChangeOver")?
            }
        }
        Ok(())
    }

    fn local_monitor(&self, what: &str, text: String) {
        if self.monitor & monitor::LOCAL != 0 {
            self.event(HostmodeEvent::LocalMonitor {
                title: format!("[TNC {}: {what}]", self.params.parameter_text()),
                text,
            });
        }
    }

    fn pactor_command(&mut self, handle: u16, command: &str, what: &str) -> Res<()> {
        if let Ok(ch) = u8::try_from(handle) {
            let r = self.cmd(ch, command)?;
            self.local_monitor(what, r.text());
        }
        Ok(())
    }

    /// The init commands of the settings, after "U0" (`msg_initparameter`). Commands that
    /// would disturb the device (connect, disconnect, monitor, channels, calls) are skipped.
    fn send_init(&mut self) -> Res<()> {
        self.cmd(0, "U0")?;
        let mut v = String::new();
        for line in self.params.init.clone() {
            let s = line.trim();
            v.push_str(&format!("  {s}: "));
            if let Some(first) = s.chars().next() {
                if "CDMYIQ".contains(first.to_ascii_uppercase()) {
                    v.push_str("ignoriert");
                } else {
                    let r = self.cmd(0, s)?;
                    if r.data.is_empty() {
                        v.push_str("ok");
                    } else {
                        v.push_str(&format!("\"{}\"", r.text()));
                    }
                }
            }
            v.push('\r');
        }
        self.local_monitor("Init", v);
        Ok(())
    }

    /// `msg_connect`
    fn connect(&mut self, c: HostmodeCommand) -> Res<()> {
        let HostmodeCommand::Connect { request, port, ref path, ref my_calls, deadline } = c else {
            return Ok(());
        };
        let reply = |h: &Self, result| {
            h.event(HostmodeEvent::ConnectResult { request, result });
        };
        if Instant::now() > deadline {
            self.debug("Connect: abgelaufen");
            reply(self, Err(ConnectError::Timeout));
            return Ok(());
        }
        // "C" + path and "I " + call must fit into one command
        if to_latin1(path).len() > MAX_ARGUMENT
            || my_calls.iter().any(|m| to_latin1(m).len() > MAX_ARGUMENT)
        {
            self.debug("Connect: Pfad oder Rufzeichen zu lang");
            reply(self, Err(ConnectError::DeviceError));
            return Ok(());
        }

        if let Some(pc) = self.pactor
            && port == 255
        {
            let t = self.cmd(pc, "C")?.text();
            let result = if starts_text(&t, "*** SIMULT") {
                Err(ConnectError::NotSimultaneous)
            } else if starts_text(&t, "CHANNEL NO") {
                if self.links.contains_key(&pc) {
                    // the TNC is still ending the old link: try again
                    self.inbox.push_back(c);
                    self.pause(Duration::from_millis(50));
                    return Ok(());
                }
                let Some(my_call) = my_calls.first() else {
                    reply(self, Err(ConnectError::NoSsid));
                    return Ok(());
                };
                self.set_connect_call(pc, my_call)?;
                let r = self.cmd(pc, &format!("C{path}"))?;
                let t = r.text();
                if r.code == frame::OK {
                    self.debug("Connect erfolgreich.");
                    self.links.insert(pc, Link::new(path, true, false));
                    Ok((u16::from(pc), my_call.clone()))
                } else if starts_text(&t, "*** SIMULT") {
                    Err(ConnectError::NotSimultaneous)
                } else {
                    self.debug(format!("Connect fehlgeschlagen ({t})"));
                    Err(ConnectError::DeviceError)
                }
            } else {
                Err(ConnectError::ChannelAlreadyConnected)
            };
            reply(self, result);
            return Ok(());
        }

        let mut result = Err(ConnectError::DeviceError);
        let mut found = false;
        let mut channel_error = false;
        for ch in (1..=self.channel_count).rev() {
            if self.pactor == Some(ch) {
                continue;
            }
            let r = self.cmd(ch, "C")?;
            // an error answer (INVALID CHANNEL) is no busy channel
            if r.code == frame::ERROR {
                channel_error = true;
            }
            let t = r.text();
            if starts_text(&t, "*** SIMULT") {
                result = Err(ConnectError::NotSimultaneous);
                break;
            }
            if !starts_text(&t, "CHANNEL NO") {
                continue;
            }
            found = true;
            if self.links.contains_key(&ch) {
                // the TNC is still ending the old link: try again
                self.inbox.push_back(c);
                self.pause(Duration::from_millis(50));
                return Ok(());
            }
            result = Err(ConnectError::NoSsid);
            for my_call in my_calls {
                self.set_connect_call(ch, my_call)?;
                let mut p = if port >= 0 { format!("{port}:") } else { String::new() };
                p.push_str(path);
                self.debug(format!("Connecte...: {p}"));
                let r = self.cmd(ch, &format!("C{p}"))?;
                let t = r.text();
                if r.code == frame::OK {
                    self.debug("Connect erfolgreich.");
                    self.links.insert(ch, Link::new(path, true, false));
                    result = Ok((u16::from(ch), my_call.clone()));
                    break;
                } else if starts_text(&t, "STATION AL") {
                    self.debug("Station bereits verbunden...");
                } else if starts_text(&t, "*** SIMULT") {
                    result = Err(ConnectError::NotSimultaneous);
                    break;
                } else {
                    self.debug(format!("Connect fehlgeschlagen ({t})"));
                    result = Err(ConnectError::DeviceError);
                    break;
                }
            }
            break;
        }
        // every channel answered "C" with a link: all are busy
        if !found
            && !channel_error
            && self.channel_count >= 1
            && result == Err(ConnectError::DeviceError)
        {
            result = Err(ConnectError::NoFreeChannel);
        }
        reply(self, result);
        Ok(())
    }

    fn set_connect_call(&mut self, ch: u8, my_call: &str) -> Res<()> {
        self.debug(format!("Verwende MyCall {my_call}"));
        let r = self.cmd(ch, &format!("I {my_call}"))?;
        if r.code > frame::OK || !r.data.is_empty() {
            self.debug(format!("MyCall-setzen fehlgeschlagen ({})", r.text()));
        }
        Ok(())
    }

    // --- end

    /// Disconnects the links, unless they are kept (Paxon ends).
    fn drop_links(&mut self) -> Result<(), ()> {
        let keep = self.flags.keep_links();
        for ch in self.links.keys().copied().collect::<Vec<_>>() {
            if keep {
                continue;
            }
            // a dead TNC lets every command wait for its timeout: each link is progress for
            // the owner waiting for the end; once it has given up, the links just go
            self.flags.alive();
            if self.flags.abandoned() {
                self.remove_link(ch, Reason::Normal, None);
                continue;
            }
            // not on the unproto channel 0 and the poll channel 255
            if (1..=254).contains(&ch)
                && let Err(Halt::Failed(e)) = self.transact(ch, true, b"D")
            {
                self.sink.status(DeviceStatus::Error, e.to_string());
                for ch in self.links.keys().copied().collect::<Vec<_>>() {
                    self.remove_link(ch, Reason::Normal, None);
                }
                return Err(());
            }
            self.remove_link(ch, Reason::Normal, None);
        }
        Ok(())
    }

    /// The deinit commands of the settings, monitor off, back into terminal mode.
    fn deinit(&mut self) {
        self.debug("TNC deinitialisieren...");
        let mut lines: Vec<String> = self
            .params
            .deinit
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        lines.extend(["MN", "Z3", "S0"].map(String::from));
        for s in lines {
            self.flags.alive();
            if self.flags.abandoned() || self.transact(0, true, &to_latin1(&s)).is_err() {
                return;
            }
        }
        self.debug("TNC in den Terminalmodus schalten...");
        if !self.write(b"\x00\x01\x05JHOST0") {
            self.debug("FEHLER beim Schalten in den Terminalmodus.");
        }
    }
}
