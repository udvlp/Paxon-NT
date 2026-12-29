//! PC/FlexNet (DK7WJ): a layer 2 kernel in Windows, reached through `flxapi32.dll`. Like a
//! hostmode TNC it keeps the links itself, so the device reports and takes the link events
//! and commands of [`crate::hostmode`]; handles are FlexNet QSO numbers.
//!
//! The kernel interface (the DLL binding) is in the crate `flexnet_api`. The poll loop works
//! on a [`Kernel`], so that it can be tested without the DLL. `flxapi32.dll` is a 32-bit DLL:
//! a 32-bit Paxon loads it directly, a 64-bit Paxon starts the 32-bit helper
//! `paxon-flexnet.exe` and forwards the kernel calls to it ([`ProxyKernel`]). Other systems
//! than Windows report that FlexNet is not available.
//!
//! The named events of the kernel are not waited on, the loop polls every 20 ms; the monitor
//! is polled in the device thread (every 200 ms); an incoming SABM is reported
//! ([`LinkEvent::Incoming`]) and answered when paxcore sends [`LinkCommand::Accept`]
//! or [`LinkCommand::Refuse`].

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::hostmode::{
    ConnectError, DiscLevel, FrameType, LinkCommand, LinkDevice, LinkEvent, LinkSink, LinkStatus,
    MonitorFrame, RadioId, RadioPort, Reason, Refusal, Startup, monitor,
};
use crate::shutdown::{CloseLimits, Handle, StopFlags};
use crate::{Detail, DeviceEvent, DeviceStatus, FlexFault, FlexStart};

pub use flexnet_api::{
    DIGIS, FramePath, Kernel, KernelError, KernelMonitor, MAX_INFO, STATE_MASK, STATE_RX_TEXT, cmd,
    stat,
};

#[cfg(windows)]
mod elevated;
mod proxy;
pub use flexnet_api::proto;
pub use flexnet_api::proto::PROTOCOL_VERSION;
pub use proxy::{HELPER_ENV, HELPER_ENV_READ, HelperError, ProxyFrame, ProxyKernel, helper_path};

pub const DEVICE_NAME: &str = "PC/FlexNet";

/// Why the device has no kernel; shown as the device error.
#[derive(Debug)]
pub enum LoadError {
    /// The DLL in this process (a 32-bit Paxon), or no FlexNet on this system.
    Kernel(KernelError),
    /// The helper process (a 64-bit Paxon).
    Helper(HelperError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Kernel(e) => e.fmt(f),
            LoadError::Helper(e) => e.fmt(f),
        }
    }
}

impl LoadError {
    /// The failure as the status of the device shows it.
    pub fn fault(&self) -> FlexFault {
        match self {
            LoadError::Kernel(e) => FlexFault::from(e),
            LoadError::Helper(e) => e.fault(),
        }
    }
}

impl std::error::Error for LoadError {
    // the text is the inner error's own
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Kernel(e) => e.source(),
            LoadError::Helper(e) => e.source(),
        }
    }
}

impl From<KernelError> for LoadError {
    fn from(e: KernelError) -> Self {
        LoadError::Kernel(e)
    }
}

impl From<HelperError> for LoadError {
    fn from(e: HelperError) -> Self {
        LoadError::Helper(e)
    }
}

/// Why a kernel is lost: the helper's failure, or the text of another.
fn fault_of(e: &(dyn std::error::Error + 'static)) -> FlexFault {
    match e.downcast_ref::<HelperError>() {
        Some(h) => h.fault(),
        None => FlexFault::Other(e.to_string()),
    }
}

/// The radio ports: one for the digipeater module, else one per active channel.
pub fn radio_ports(digi: bool, channels: &[(u8, String)]) -> Vec<RadioPort> {
    if digi {
        return vec![RadioPort {
            name: "FlexNet Digi".to_string(),
            handle: RadioId::Port(16),
            id: "FLEXDIGI".to_string(),
        }];
    }
    channels
        .iter()
        .filter(|(n, _)| *n < 16)
        .map(|(n, name)| RadioPort {
            name: name.clone(),
            handle: RadioId::Port(*n),
            id: format!("FLEX{n:02}"),
        })
        .collect()
}

/// The path for `build_frame`: on channels 1..15 the channel goes in front of the digipeaters
/// ("DB0ABC 3 DB0XYZ").
pub fn connect_path(path: &str, port: RadioId) -> String {
    let path = path.trim();
    let Some(port @ 1..=15) = port.number() else {
        return path.to_string();
    };
    match path.split_once(' ') {
        Some((call, digis)) => format!("{call} {port} {}", digis.trim()),
        None => format!("{path} {port}"),
    }
}

/// The channel in a path of the kernel ([`connect_path`]), if it names one.
pub fn path_channel(path: &str) -> Option<RadioId> {
    let channel = path.split_whitespace().skip(1).find_map(|w| w.parse::<u8>().ok());
    channel.filter(|n| *n < 16).map(RadioId::Port)
}

/// The digipeaters of a monitored frame: "DB0ABC* DB0XYZ" (the star after the last one that
/// has repeated it).
pub fn monitor_digis(digis: &[String], next_digi: u8) -> String {
    let mut s = String::new();
    for (i, d) in digis.iter().take(DIGIS).enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(d);
        if i + 1 == next_digi as usize {
            s.push('*');
        }
    }
    s
}

/// A monitored frame as Paxon shows it, or None when the monitor setting leaves it out.
pub fn monitor_frame(m: &KernelMonitor, flags: u32) -> Option<MonitorFrame> {
    let kind = FrameType::from_u8(m.frame_type)?;
    let text = match kind {
        FrameType::I => {
            if flags & monitor::INFORMATION == 0 {
                return None;
            }
            if flags & monitor::INFORMATION_CONTENT != 0 { m.text.clone() } else { Vec::new() }
        }
        FrameType::Ui => {
            if flags & monitor::UNPROTO == 0 {
                return None;
            }
            m.text.clone()
        }
        _ => {
            if flags & monitor::STATUS == 0 {
                return None;
            }
            Vec::new()
        }
    };
    Some(MonitorFrame {
        port: m.port,
        src: m.src.clone(),
        dest: m.dest.clone(),
        digis: monitor_digis(&m.digis, m.next_digi),
        pid: m.pid,
        kind,
        rx_seq: m.rx_seq,
        tx_seq: m.ns,
        command: m.cmd,
        poll_final: m.pf,
        dama: m.dama,
        sent: m.tx,
        text,
    })
}

/// Times of the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// Pause between two rounds.
    pub poll: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing { poll: Duration::from_millis(20) }
    }
}

#[derive(Debug, Clone)]
struct Link {
    qso: u16,
    my_call: String,
    path: String,
    /// Connect sent, the other station has not answered yet.
    connecting: bool,
    queue: VecDeque<Vec<u8>>,
    /// What it receives is left in the kernel ([`LinkCommand::Hold`]).
    held: bool,
    status: Option<LinkStatus>,
}

/// The poll loop.
pub struct FlexHost<K: Kernel> {
    kernel: K,
    sink: LinkSink,
    commands: Receiver<LinkCommand>,
    flags: Arc<StopFlags>,
    timing: Timing,
    links: Vec<Link>,
    /// SABMs reported and not yet answered.
    pending: HashSet<u16>,
    /// SABMs Paxon does not answer ([`Refusal::Ignore`]), while the kernel still gives them.
    ignored: HashSet<u16>,
    own_calls: Vec<String>,
    monitor: u32,
    ports: Vec<RadioPort>,
    version: String,
}

impl<K: Kernel> FlexHost<K> {
    pub fn new(
        kernel: K,
        startup: Startup,
        sink: LinkSink,
        commands: Receiver<LinkCommand>,
        flags: Arc<StopFlags>,
        timing: Timing,
    ) -> Self {
        let mut h = FlexHost {
            kernel,
            sink,
            commands,
            flags,
            timing,
            links: Vec::new(),
            pending: HashSet::new(),
            ignored: HashSet::new(),
            own_calls: startup.own_calls.concat(),
            monitor: startup.monitor,
            ports: Vec::new(),
            version: String::new(),
        };
        for r in startup.restored {
            h.links.push(Link {
                qso: r.handle,
                my_call: r.my_call,
                path: r.path,
                connecting: false,
                queue: VecDeque::new(),
                held: false,
                status: None,
            });
        }
        h
    }

    fn event(&self, e: LinkEvent) {
        self.sink.send(e);
    }

    fn debug(&self, text: impl Into<String>) {
        self.sink.debug(text);
    }

    /// Runs until stopped; then the links are disconnected, or held in the kernel when Paxon
    /// ends. Returns the sink for the last event.
    pub fn run(mut self) -> LinkSink {
        self.version = self.kernel.version();
        self.check_restored();
        self.update_ports(true);
        if let Some(e) = self.kernel.failure().map(fault_of) {
            self.fail(e);
            return self.sink;
        }
        self.sink.device(DeviceEvent::Opened {
            radio_name: DEVICE_NAME.to_string(),
            radio_id: "FLEX".to_string(),
        });
        self.sink.status(DeviceStatus::Ready, Detail::None);
        if self.monitor & monitor::ENABLED != 0 {
            self.kernel.set_monitor(true);
        }

        let mut count: u32 = 0;
        while !self.flags.stopped() {
            if let Some(e) = self.kernel.failure().map(fault_of) {
                self.fail(e);
                return self.sink;
            }
            self.poll_links();
            if count.is_multiple_of(8) {
                self.check_sabms();
            }
            if count.is_multiple_of(10) {
                self.poll_monitor(count.is_multiple_of(160));
            }
            if count.is_multiple_of(50) {
                self.update_ports(false);
            }
            self.process_commands();
            count = count.wrapping_add(1);
            match self.commands.recv_timeout(self.timing.poll) {
                Ok(c) => self.handle(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.flags.stop(false),
            }
        }

        let keep = self.flags.keep_links();
        for l in std::mem::take(&mut self.links) {
            // each link is progress for the owner waiting for the end; once it has given up,
            // the links only go out of the channels
            self.flags.alive();
            if self.flags.abandoned() {
                if !keep {
                    self.event(LinkEvent::Disconnected {
                        handle: l.qso,
                        reason: Reason::Normal,
                        path: None,
                    });
                }
            } else if keep {
                // the kernel holds the link until the next start
                self.kernel.cmd(cmd::LONG_HOLD, l.qso);
            } else {
                self.kernel.cmd(cmd::STOP_QSO, l.qso);
                self.event(LinkEvent::Disconnected {
                    handle: l.qso,
                    reason: Reason::Normal,
                    path: None,
                });
            }
        }
        if self.kernel.monitor_active() {
            self.kernel.set_monitor(false);
        }
        self.kernel.exit();
        self.sink
    }

    /// The kernel is lost (the helper died): like a hard port error, the device goes into the
    /// error state and every link fails.
    fn fail(&mut self, e: FlexFault) {
        self.debug(format!("Abbruch: {e}"));
        self.sink.status(DeviceStatus::Error, Detail::Flex(e));
        self.pending.clear();
        self.ignored.clear();
        for l in std::mem::take(&mut self.links) {
            self.event(LinkEvent::Disconnected {
                handle: l.qso,
                reason: Reason::LinkFailure,
                path: None,
            });
        }
    }

    /// The radio ports; reported when they changed.
    fn update_ports(&mut self, always: bool) {
        let channels = if self.kernel.digi() { Vec::new() } else { self.kernel.channels() };
        let ports = radio_ports(self.kernel.digi(), &channels);
        if always || ports != self.ports {
            self.ports = ports;
            let mut version = format!("{DEVICE_NAME} Kernel Version {}", self.version);
            if self.kernel.digi() {
                version.push_str(" mit Digipeater-Modul");
            }
            self.event(LinkEvent::Info {
                device_name: DEVICE_NAME.to_string(),
                version,
                ports: self.ports.clone(),
                pactor_channel: None,
            });
        }
    }

    /// Links saved when Paxon ended must still be in the kernel with the same calls.
    fn check_restored(&mut self) {
        let mut keep = Vec::new();
        for l in std::mem::take(&mut self.links) {
            let mut ok = false;
            if self.kernel.stat(stat::STATE, l.qso) & STATE_MASK >= 2 {
                match self.kernel.frame_path(l.qso) {
                    Some(fp) => {
                        ok = fp.src == l.my_call && fp.path() == l.path;
                        self.debug(format!(
                            "FlexNet-QSO {} > {}, gespeichert {} > {}: {}",
                            fp.src,
                            fp.path(),
                            l.my_call,
                            l.path,
                            if ok { "gleich" } else { "verschieden" }
                        ));
                    }
                    None => self.debug("l2_get_f lieferte NIL."),
                }
            }
            if ok {
                keep.push(l);
            } else {
                self.event(LinkEvent::Disconnected {
                    handle: l.qso,
                    reason: Reason::LinkFailure,
                    path: None,
                });
            }
        }
        self.links = keep;
    }

    /// State, received text and sending of every link.
    fn poll_links(&mut self) {
        let mut i = 0;
        while i < self.links.len() {
            let qso = self.links[i].qso;
            let st = self.kernel.stat(stat::STATE, qso);
            if self.links[i].connecting
                && st & STATE_MASK >= 5
                && let Some(fp) = self.kernel.frame_path(qso)
            {
                let l = &mut self.links[i];
                l.connecting = false;
                l.my_call = fp.src.clone();
                l.path = fp.path();
                self.event(LinkEvent::Connected { handle: qso, path: fp.path() });
            }
            // (once the link has ended the rest is taken in any case)
            if st & STATE_RX_TEXT != 0 && !(self.links[i].held && st & STATE_MASK > 1) {
                for _ in 0..28 {
                    let Some(data) = self.kernel.get_i(qso) else {
                        break;
                    };
                    self.event(LinkEvent::Data { handle: qso, data });
                    self.kernel.cmd(cmd::I_ACK, qso);
                }
            }
            match st & STATE_MASK {
                // the other station is not heard (any more)
                0 => {
                    self.links.remove(i);
                    self.event(LinkEvent::Disconnected {
                        handle: qso,
                        reason: Reason::LinkFailure,
                        path: None,
                    });
                    continue;
                }
                // busy, or the link was ended
                1 => {
                    let l = self.links.remove(i);
                    self.event(LinkEvent::Disconnected {
                        handle: qso,
                        reason: if l.connecting { Reason::Busy } else { Reason::Normal },
                        path: None,
                    });
                    continue;
                }
                _ => {}
            }

            let unack = self.kernel.stat(stat::UNACK, qso) as u8;
            for _ in 0..14u8.saturating_sub(unack) {
                let Some(data) = self.links[i].queue.front() else {
                    break;
                };
                if !self.kernel.ialloc(qso, data.len()) {
                    break;
                }
                let data = self.links[i].queue.pop_front().unwrap_or_default();
                self.kernel.send_frame(qso, &data);
            }

            let state = (st & 0x3F) as u8;
            let status = LinkStatus {
                state,
                ax25_state: state,
                unack: self.kernel.stat(stat::UNACK, qso) as u8 as usize
                    + self.links[i].queue.len(),
                tries: u32::from(self.kernel.stat(stat::TRIES, qso) as u8),
                max_frame: Some(u32::from(self.kernel.stat(stat::MAX_FRAME, qso) as u8)),
                frack: Some(u32::from(self.kernel.stat(stat::FRACK, qso))),
                // state 4: the disconnect is in progress
                disconnecting: st & STATE_MASK == 4,
                window: None,
            };
            if self.links[i].status != Some(status) {
                self.links[i].status = Some(status);
                self.event(LinkEvent::LinkStatus { handle: qso, status });
            }
            i += 1;
        }
    }

    /// SABMs to the own calls.
    fn check_sabms(&mut self) {
        let mut waiting = HashSet::new();
        for call in self.own_calls.clone() {
            let qso = self.kernel.get_sabm(&call);
            if qso == 0 {
                continue;
            }
            waiting.insert(qso);
            if self.pending.contains(&qso)
                || self.ignored.contains(&qso)
                || self.link_index(qso).is_some()
            {
                continue;
            }
            let Some(fp) = self.kernel.frame_path(qso) else {
                continue;
            };
            self.pending.insert(qso);
            let path = fp.path();
            self.event(LinkEvent::Incoming {
                handle: qso,
                radio: path_channel(&path),
                path,
                my_call: fp.src,
                connect_text: true,
            });
        }
        // the kernel has dropped the others (the station gave up); it uses their numbers
        // again, for SABMs that have to be reported
        self.pending.retain(|q| waiting.contains(q));
        self.ignored.retain(|q| waiting.contains(q));
    }

    fn poll_monitor(&mut self, check: bool) {
        if self.monitor & monitor::ENABLED == 0 {
            return;
        }
        if check && !self.kernel.monitor_active() {
            self.debug("Monitor verloren");
            self.kernel.set_monitor(true);
        }
        while let Some(m) = self.kernel.next_monitor() {
            if let Some(f) = monitor_frame(&m, self.monitor) {
                self.event(LinkEvent::Monitor(f));
            }
        }
    }

    fn process_commands(&mut self) {
        while let Ok(c) = self.commands.try_recv() {
            self.handle(c);
        }
    }

    fn link_index(&self, qso: u16) -> Option<usize> {
        self.links.iter().position(|l| l.qso == qso)
    }

    fn handle(&mut self, c: LinkCommand) {
        match c {
            LinkCommand::Connect { request, port, path, my_calls, deadline } => {
                let result = if Instant::now() > deadline {
                    Err(ConnectError::Timeout)
                } else {
                    self.connect(port, &path, &my_calls)
                };
                self.event(LinkEvent::ConnectResult { request, result });
            }
            LinkCommand::Accept { handle } => {
                let known = self.pending.remove(&handle);
                let linked = self.link_index(handle).is_some();
                // Whether the kernel still has the SABM decides, not `pending`: that is
                // pruned to what the kernel gave in the last poll, and it is not certain
                // that it gives a waiting SABM in every poll.
                // The SABM is gone (the station gave up meanwhile): Paxon has a connection
                // for it already, which ends here.
                let path = if known || !linked { self.kernel.frame_path(handle) } else { None };
                let Some(fp) = path else {
                    if !linked {
                        self.debug(format!("Verbindungswunsch {handle} besteht nicht mehr."));
                        self.event(LinkEvent::Disconnected {
                            handle,
                            reason: Reason::LinkFailure,
                            path: None,
                        });
                    }
                    return;
                };
                self.debug(format!("Verbindungswunsch von {} akzeptiert.", fp.dest));
                self.kernel.cmd(cmd::SABM_RESP, handle);
                self.kernel.cmd(cmd::PACK, handle);
                self.links.push(Link {
                    qso: handle,
                    my_call: fp.src.clone(),
                    path: fp.path(),
                    connecting: false,
                    queue: VecDeque::new(),
                    held: false,
                    status: None,
                });
            }
            LinkCommand::Refuse { handle, how } => {
                if self.pending.remove(&handle) {
                    match how {
                        Refusal::Busy { .. } => {
                            self.debug("Verbindungswunsch abgelehnt.");
                            self.kernel.cmd(cmd::SABM_DM, handle);
                        }
                        // not answered; the kernel keeps giving it until the station gives
                        // up, and it is not reported again
                        Refusal::Ignore => {
                            self.debug("Verbindungswunsch ignoriert.");
                            self.ignored.insert(handle);
                        }
                    }
                }
            }
            LinkCommand::Disconnect { handle, level } => {
                // FlexNet reuses QSO numbers: never stop a QSO that is no longer this link's
                let Some(i) = self.link_index(handle) else {
                    return;
                };
                match level {
                    DiscLevel::End => self.kernel.cmd(cmd::STOP_QSO, handle),
                    DiscLevel::Cancel => self.kernel.cmd(cmd::CANCEL_QSO, handle),
                    DiscLevel::Kill => {
                        self.kernel.cmd(cmd::KILL_QSO, handle);
                        self.links.remove(i);
                        self.event(LinkEvent::Disconnected {
                            handle,
                            reason: Reason::Normal,
                            path: None,
                        });
                    }
                }
            }
            LinkCommand::Send { handle, data } => match self.link_index(handle) {
                Some(i) => self.links[i].queue.extend(data.chunks(MAX_INFO).map(<[u8]>::to_vec)),
                None => self.debug(format!("Daten für QSO {handle} ohne Verbindung")),
            },
            LinkCommand::Hold { handle, on } => {
                if let Some(i) = self.link_index(handle) {
                    self.links[i].held = on;
                }
            }
            LinkCommand::SendUi { port, dest, my_call, text } => {
                let dest = match port.number() {
                    Some(n) => format!("{dest} {n}"),
                    None => dest,
                };
                // a frame per 256 bytes (an empty text: one empty frame, as the AX.25 engine
                // sends it)
                let mut chunks: Vec<&[u8]> = text.chunks(MAX_INFO).collect();
                if chunks.is_empty() {
                    chunks.push(&[]);
                }
                for chunk in chunks {
                    if !self.kernel.send_ui(&my_call, &dest, chunk) {
                        self.debug("l2_send_ui fehlgeschlagen");
                    }
                }
            }
            LinkCommand::OwnCalls(calls) => self.own_calls = calls.concat(),
            LinkCommand::Monitor(m) => {
                if m != self.monitor {
                    self.monitor = m;
                    self.kernel.set_monitor(m & monitor::ENABLED != 0);
                }
            }
            LinkCommand::InitCommands(_)
            | LinkCommand::DeinitCommands(_)
            | LinkCommand::PactorBreakIn { .. }
            | LinkCommand::TestSignal(_)
            | LinkCommand::View { .. }
            | LinkCommand::Ping { .. }
            | LinkCommand::PactorChangeOver { .. } => {}
        }
    }

    /// A connect: the own calls in turn until one has no link to the station.
    fn connect(
        &mut self,
        port: RadioId,
        path: &str,
        my_calls: &[String],
    ) -> Result<(u16, String), ConnectError> {
        let path = connect_path(path, port);
        for my_call in my_calls {
            let channel = port.number().unwrap_or(0);
            let (mut frame, fp) = self.kernel.build_frame(my_call, &path, channel);
            self.debug(format!("MyCall: {my_call} Call: {}", fp.dest));
            if *my_call == fp.dest {
                continue;
            }
            let existing = self.kernel.qso_of(&mut frame);
            let free = if existing == 0 {
                self.debug("Kein QSO gefunden");
                true
            } else if self.kernel.stat(stat::STATE, existing) & STATE_MASK >= 2 {
                self.debug("Bestehendes QSO gefunden (connected)");
                false
            } else {
                self.debug("Bestehendes QSO gefunden (disconnected)");
                true
            };
            if !free {
                continue;
            }
            let qso = self.kernel.connect(&mut frame);
            if qso == 0 {
                return Err(ConnectError::DeviceError);
            }
            self.links.retain(|l| l.qso != qso);
            self.links.push(Link {
                qso,
                my_call: my_call.clone(),
                path: fp.path(),
                connecting: true,
                queue: VecDeque::new(),
                held: false,
                status: None,
            });
            return Ok((qso, my_call.clone()));
        }
        self.debug("Keine freie SSID gefunden.");
        Err(ConnectError::NoSsid)
    }
}

/// A running FlexNet device.
pub struct FlexnetDevice(Handle<LinkCommand>);

impl FlexnetDevice {
    /// Loads the DLL (64-bit: through the helper `paxon-flexnet.exe`) and starts the kernel in
    /// the device thread. It reports `Init`, then `Opened`, [`LinkEvent::Info`] and
    /// `Ready`, or `Error` (DLL not found, the helper is missing, on other systems than Windows
    /// not available).
    #[cfg(windows)]
    pub fn open(startup: Startup, sink: LinkSink) -> Self {
        Self::open_kernel(load, startup, sink, Timing::default())
    }

    /// There is no FlexNet: the device reports `Init`, then `Error`.
    #[cfg(not(windows))]
    pub fn open(startup: Startup, sink: LinkSink) -> Self {
        let run = |(sink, startup): (LinkSink, Startup), _, _| {
            sink.status(DeviceStatus::Init, Detail::FlexStart(FlexStart::LoadingDll));
            let sink = not_loaded(sink, startup, KernelError::Unavailable.into());
            sink.device(DeviceEvent::Closed);
        };
        FlexnetDevice(Handle::spawn("flexnet".to_string(), (sink, startup), run, not_started))
    }

    /// Starts the device thread on the kernel `load` gives (tests).
    pub fn open_kernel<K: Kernel + 'static>(
        load: impl FnOnce(&LinkSink) -> Result<K, LoadError> + Send + 'static,
        startup: Startup,
        sink: LinkSink,
        timing: Timing,
    ) -> Self {
        let run = move |(sink, startup): (LinkSink, Startup), rx, flags| {
            sink.status(DeviceStatus::Init, Detail::FlexStart(FlexStart::LoadingDll));
            let sink = match load(&sink) {
                Ok(kernel) => FlexHost::new(kernel, startup, sink, rx, flags, timing).run(),
                Err(e) => not_loaded(sink, startup, e),
            };
            sink.device(DeviceEvent::Closed);
        };
        FlexnetDevice(Handle::spawn("flexnet".to_string(), (sink, startup), run, not_started))
    }

    /// How long [`LinkDevice::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl LinkDevice for FlexnetDevice {
    fn command(&self, command: LinkCommand) -> bool {
        self.0.send(command)
    }

    /// A thread that does not end in time is left running; it skips the rest of its teardown.
    fn close(&mut self, keep_links: bool) {
        self.0.close(keep_links);
    }
}

/// The kernel could not be loaded: the error, and the restored links end (they would stay in
/// their channels).
fn not_loaded(sink: LinkSink, startup: Startup, e: LoadError) -> LinkSink {
    sink.status(DeviceStatus::Error, Detail::Flex(e.fault()));
    disconnect_restored(&sink, startup);
    sink
}

/// The device thread did not start ([`Handle::spawn`]).
fn not_started((sink, startup): (LinkSink, Startup), e: std::io::Error) {
    sink.status(DeviceStatus::Error, crate::not_started("flexnet", &e));
    disconnect_restored(&sink, startup);
    sink.device(DeviceEvent::Closed);
}

/// Links restored before the start end: the kernel that held them is not there.
fn disconnect_restored(sink: &LinkSink, startup: Startup) {
    for r in startup.restored {
        sink.send(LinkEvent::Disconnected {
            handle: r.handle,
            reason: Reason::LinkFailure,
            path: None,
        });
    }
}

/// A 32-bit Paxon loads the DLL itself.
#[cfg(all(windows, target_pointer_width = "32"))]
fn load(sink: &LinkSink) -> Result<flexnet_api::dll::Dll, LoadError> {
    let d = flexnet_api::dll::Dll::load()?;
    sink.status(DeviceStatus::Init, Detail::FlexStart(FlexStart::KernelInit));
    Ok(d.init()?)
}

/// A 64-bit Paxon cannot load the 32-bit DLL: the helper next to the program does. When the
/// DLL needs administrator rights that Paxon lacks, the helper is started again with them
/// (one UAC prompt); Paxon itself keeps running without them.
#[cfg(all(windows, not(target_pointer_width = "32")))]
fn load(sink: &LinkSink) -> Result<ProxyKernel, LoadError> {
    let exe = helper_path();
    sink.status(DeviceStatus::Init, Detail::FlexStart(FlexStart::StartingHelper));
    sink.debug(format!("FlexNet-Hilfsprogramm: {}", exe.display()));
    match ProxyKernel::spawn(&exe, &[]) {
        Err(HelperError::Kernel(code)) if code == KernelError::DllInitFailed.code() => {
            sink.status(DeviceStatus::Init, Detail::FlexStart(FlexStart::StartingHelperElevated));
            sink.debug("FlexNet-Hilfsprogramm: mit Administratorrechten".to_string());
            Ok(ProxyKernel::spawn_elevated(&exe, &[], true)?)
        }
        r => Ok(r?),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::sync::mpsc;

    use super::*;
    use crate::hostmode::RestoredLink;

    #[test]
    fn ports() {
        let ch = vec![(0, "AFSK 1200".to_string()), (3, "FSK 9600".to_string())];
        let p = radio_ports(false, &ch);
        assert_eq!(p[1].handle, RadioId::Port(3));
        assert_eq!(p[1].id, "FLEX03");
        assert_eq!(p[1].name, "FSK 9600");
        assert_eq!(radio_ports(true, &ch)[0].id, "FLEXDIGI");
    }

    #[test]
    fn paths() {
        assert_eq!(connect_path("DB0ABC", RadioId::Port(3)), "DB0ABC 3");
        assert_eq!(connect_path("DB0ABC DB0XYZ", RadioId::Port(3)), "DB0ABC 3 DB0XYZ");
        assert_eq!(connect_path("DB0ABC DB0XYZ", RadioId::Port(0)), "DB0ABC DB0XYZ");
        assert_eq!(connect_path("DB0ABC", RadioId::Port(16)), "DB0ABC");
        assert_eq!(connect_path("DB0ABC", RadioId::Only), "DB0ABC");
        let fp =
            FramePath { src: "DL1XYZ".into(), dest: "DB0ABC".into(), digis: "3 DB0XYZ".into() };
        assert_eq!(fp.path(), "DB0ABC 3 DB0XYZ");
        let d = ["DB0AAA".to_string(), "DB0BBB".to_string()];
        assert_eq!(monitor_digis(&d, 1), "DB0AAA* DB0BBB");
        assert_eq!(monitor_digis(&d, 0), "DB0AAA DB0BBB");
    }

    #[test]
    fn monitor_filter() {
        let m = |t| KernelMonitor {
            frame_type: t,
            src: "DL1XYZ".into(),
            dest: "CQ".into(),
            text: b"hi".to_vec(),
            tx: true,
            ..Default::default()
        };
        let all = monitor::ENABLED | monitor::INFORMATION_CONTENT;
        let ui = monitor_frame(&m(10), all).unwrap();
        assert_eq!((ui.kind, ui.text.as_slice(), ui.sent), (FrameType::Ui, &b"hi"[..], true));
        assert_eq!(monitor_frame(&m(1), all).unwrap().text, b"hi");
        assert!(monitor_frame(&m(1), monitor::ENABLED).unwrap().text.is_empty());
        assert!(monitor_frame(&m(2), all).unwrap().text.is_empty());
        assert!(monitor_frame(&m(2), monitor::UNPROTO).is_none());
        assert!(monitor_frame(&m(10), monitor::STATUS).is_none());
        assert!(monitor_frame(&m(11), all).is_none());
    }

    /// A kernel in memory.
    #[derive(Default)]
    struct State {
        states: HashMap<u16, u16>,
        paths: HashMap<u16, FramePath>,
        rx: HashMap<u16, VecDeque<Vec<u8>>>,
        sabm: HashMap<String, u16>,
        cmds: Vec<(u8, u16)>,
        sent: Vec<(u16, Vec<u8>)>,
        ui: Vec<(String, String, Vec<u8>)>,
        next_qso: u16,
        monitor: VecDeque<KernelMonitor>,
        exited: bool,
        /// The kernel is lost (the helper died) after this many calls of `stat`.
        stats_left: Option<usize>,
    }

    /// The kernel, and the reason once it is lost.
    #[derive(Clone, Default)]
    struct FakeKernel(Rc<RefCell<State>>, Rc<std::cell::OnceCell<HelperError>>);

    impl Kernel for FakeKernel {
        type Frame = FramePath;
        fn version(&mut self) -> String {
            "3.3h".into()
        }
        fn digi(&self) -> bool {
            false
        }
        fn channels(&mut self) -> Vec<(u8, String)> {
            vec![(0, "AFSK".into())]
        }
        fn cmd(&mut self, func: u8, qso: u16) {
            let mut s = self.0.borrow_mut();
            s.cmds.push((func, qso));
            if func == cmd::SABM_RESP {
                s.states.insert(qso, 5);
            }
            if func == cmd::SABM_RESP || func == cmd::SABM_DM {
                s.sabm.retain(|_, q| *q != qso);
            }
        }
        fn stat(&mut self, func: u8, qso: u16) -> u16 {
            let mut s = self.0.borrow_mut();
            if let Some(n) = s.stats_left.as_mut() {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    let _ = self.1.set(HelperError::NoAnswer);
                }
            }
            match func {
                stat::STATE => {
                    let st = s.states.get(&qso).copied().unwrap_or(0);
                    let rx = s.rx.get(&qso).is_some_and(|q| !q.is_empty());
                    st | if rx { STATE_RX_TEXT } else { 0 }
                }
                stat::MAX_FRAME => 7,
                stat::FRACK => 3,
                _ => 0,
            }
        }
        fn frame_path(&mut self, qso: u16) -> Option<FramePath> {
            self.0.borrow().paths.get(&qso).cloned()
        }
        fn get_i(&mut self, qso: u16) -> Option<Vec<u8>> {
            self.0.borrow_mut().rx.get_mut(&qso)?.pop_front()
        }
        fn ialloc(&mut self, _qso: u16, _len: usize) -> bool {
            true
        }
        fn send_frame(&mut self, qso: u16, data: &[u8]) {
            self.0.borrow_mut().sent.push((qso, data.to_vec()));
        }
        fn get_sabm(&mut self, call: &str) -> u16 {
            self.0.borrow().sabm.get(call).copied().unwrap_or(0)
        }
        fn send_ui(&mut self, src: &str, dest: &str, text: &[u8]) -> bool {
            self.0.borrow_mut().ui.push((src.into(), dest.into(), text.to_vec()));
            true
        }
        fn build_frame(&mut self, src: &str, path: &str, _port: u8) -> (FramePath, FramePath) {
            let (dest, digis) = path.split_once(' ').unwrap_or((path, ""));
            let fp = FramePath { src: src.into(), dest: dest.into(), digis: digis.into() };
            (fp.clone(), fp)
        }
        fn qso_of(&mut self, f: &mut FramePath) -> u16 {
            let s = self.0.borrow();
            s.paths
                .iter()
                .find(|(q, p)| **p == *f && s.states.get(q).is_some_and(|&st| st >= 2))
                .map_or(0, |(q, _)| *q)
        }
        fn connect(&mut self, f: &mut FramePath) -> u16 {
            let mut s = self.0.borrow_mut();
            s.next_qso += 1;
            let q = s.next_qso;
            s.paths.insert(q, f.clone());
            s.states.insert(q, 2);
            q
        }
        fn set_monitor(&mut self, _on: bool) {}
        fn monitor_active(&mut self) -> bool {
            true
        }
        fn next_monitor(&mut self) -> Option<KernelMonitor> {
            self.0.borrow_mut().monitor.pop_front()
        }
        fn exit(&mut self) {
            self.0.borrow_mut().exited = true;
        }
        fn failure(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.1.get().map(|e| e as _)
        }
    }

    /// Runs the host in this thread with the given commands; a command `None` lets the
    /// kernel change (`step`) and polls a few rounds.
    fn run(
        kernel: FakeKernel,
        startup: Startup,
        script: Vec<Option<LinkCommand>>,
        step: impl Fn(usize, &mut State),
    ) -> Vec<LinkEvent> {
        let (ctx, crx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        let flags = Arc::new(StopFlags::default());
        let mut host = FlexHost::new(
            kernel.clone(),
            startup,
            LinkSink::new(move |e| etx.send(e).is_ok()),
            crx,
            Arc::clone(&flags),
            Timing { poll: Duration::ZERO },
        );
        host.version = host.kernel.version();
        host.check_restored();
        for (n, s) in script.into_iter().enumerate() {
            match s {
                Some(c) => {
                    ctx.send(c).unwrap();
                    host.process_commands();
                }
                None => step(n, &mut kernel.0.borrow_mut()),
            }
            for count in 0..8 {
                host.poll_links();
                if count == 0 {
                    host.check_sabms();
                    host.poll_monitor(false);
                }
            }
        }
        drop(host);
        erx.try_iter().collect()
    }

    fn startup() -> Startup {
        Startup {
            monitor: monitor::ENABLED,
            own_calls: vec![vec!["DL1XYZ".into(), "DL1XYZ-1".into()]],
            restored: Vec::new(),
        }
    }

    #[test]
    fn outgoing_link() {
        let k = FakeKernel::default();
        let connect = LinkCommand::Connect {
            request: 9,
            port: RadioId::Port(2),
            path: "DB0ABC".into(),
            my_calls: vec!["DL1XYZ".into(), "DL1XYZ-1".into()],
            deadline: Instant::now() + Duration::from_secs(8),
        };
        let script = vec![
            Some(connect.clone()),
            // the station answers and sends
            None,
            Some(LinkCommand::Send { handle: 1, data: vec![1; 300] }),
            // a second connect to the same station takes the next own call
            Some(connect),
            None,
        ];
        let events = run(k.clone(), startup(), script, |n, s| match n {
            1 => {
                s.states.insert(1, 5);
                s.rx.insert(1, VecDeque::from([b"hello".to_vec()]));
            }
            _ => {
                s.states.insert(1, 1);
            }
        });
        let results: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                LinkEvent::ConnectResult { request: 9, result } => Some(result.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(results, [Ok((1, "DL1XYZ".into())), Ok((2, "DL1XYZ-1".into()))]);
        assert!(events.contains(&LinkEvent::Connected { handle: 1, path: "DB0ABC 2".into() }));
        assert!(events.contains(&LinkEvent::Data { handle: 1, data: b"hello".to_vec() }));
        assert!(events.contains(&LinkEvent::Disconnected {
            handle: 1,
            reason: Reason::Normal,
            path: None
        }));
        let s = k.0.borrow();
        let sent: Vec<usize> = s.sent.iter().map(|(_, d)| d.len()).collect();
        assert_eq!(sent, [256, 44]);
        assert!(s.cmds.contains(&(cmd::I_ACK, 1)));
    }

    #[test]
    fn disconnect_in_progress_reported() {
        let k = FakeKernel::default();
        {
            let mut s = k.0.borrow_mut();
            s.states.insert(3, 5);
            s.paths.insert(
                3,
                FramePath { src: "DL1XYZ".into(), dest: "DB0ABC".into(), digis: String::new() },
            );
        }
        let mut st = startup();
        st.restored =
            vec![RestoredLink { handle: 3, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
        let events = run(k, st, vec![None, None], |n, s| {
            s.states.insert(3, if n == 0 { 4 } else { 1 });
        });
        let disc: Vec<(u8, bool)> = events
            .iter()
            .filter_map(|e| match e {
                LinkEvent::LinkStatus { handle: 3, status } => {
                    Some((status.state, status.disconnecting))
                }
                _ => None,
            })
            .collect();
        assert_eq!(disc, [(4, true)]);
        assert!(events.contains(&LinkEvent::Disconnected {
            handle: 3,
            reason: Reason::Normal,
            path: None
        }));
    }

    #[test]
    fn long_ui_text_in_frames_of_256() {
        let k = FakeKernel::default();
        let ui = LinkCommand::SendUi {
            port: RadioId::Port(1),
            dest: "CQ".into(),
            my_call: "DL1XYZ".into(),
            text: vec![b'x'; 600],
        };
        run(k.clone(), startup(), vec![Some(ui)], |_, _| {});
        let s = k.0.borrow();
        let sizes: Vec<usize> = s.ui.iter().map(|(_, _, t)| t.len()).collect();
        assert_eq!(sizes, [256, 256, 88]);
        assert!(s.ui.iter().all(|(src, dest, _)| src == "DL1XYZ" && dest == "CQ 1"));
    }

    #[test]
    fn channel_of_a_path() {
        assert_eq!(path_channel("DB0ABC 2"), Some(RadioId::Port(2)));
        assert_eq!(path_channel("DB0ABC 3 DB0XYZ"), Some(RadioId::Port(3)));
        assert_eq!(path_channel("DB0ABC DB0XYZ"), None);
        assert_eq!(path_channel(&connect_path("DB0ABC", RadioId::Port(16))), None);
    }

    /// A held link leaves what comes in the kernel, which keeps the station waiting; once it has
    /// ended the rest is taken.
    #[test]
    fn a_held_link_leaves_its_data_in_the_kernel() {
        let run_held = |release: bool| {
            let k = FakeKernel::default();
            let connect = LinkCommand::Connect {
                request: 9,
                port: RadioId::Port(2),
                path: "DB0ABC".into(),
                my_calls: vec!["DL1XYZ".into()],
                deadline: Instant::now() + Duration::from_secs(8),
            };
            let mut script =
                vec![Some(connect), None, Some(LinkCommand::Hold { handle: 1, on: true }), None];
            if release {
                script.push(Some(LinkCommand::Hold { handle: 1, on: false }));
            } else {
                script.push(None);
            }
            let events = run(k.clone(), startup(), script, |n, s| match n {
                1 => drop(s.states.insert(1, 5)),
                3 => drop(s.rx.insert(1, VecDeque::from([b"hello".to_vec()]))),
                _ => assert_eq!(s.rx[&1].len(), 1),
            });
            events.contains(&LinkEvent::Data { handle: 1, data: b"hello".to_vec() })
        };
        assert!(!run_held(false));
        assert!(run_held(true));
    }

    #[test]
    fn incoming_and_monitor() {
        let k = FakeKernel::default();
        {
            let mut s = k.0.borrow_mut();
            s.sabm.insert("DL1XYZ-1".into(), 7);
            s.paths.insert(
                7,
                FramePath { src: "DL1XYZ-1".into(), dest: "DB0ABC".into(), digis: String::new() },
            );
            s.monitor.push_back(KernelMonitor {
                frame_type: 10,
                src: "DL1XYZ".into(),
                dest: "CQ".into(),
                text: b"cq".to_vec(),
                ..Default::default()
            });
        }
        let script = vec![
            None,
            Some(LinkCommand::Accept { handle: 7 }),
            Some(LinkCommand::Disconnect { handle: 7, level: DiscLevel::Kill }),
        ];
        let events = run(k.clone(), startup(), script, |_, _| {});
        let incoming: Vec<_> =
            events.iter().filter(|e| matches!(e, LinkEvent::Incoming { .. })).collect();
        // reported once while waiting for the answer
        assert_eq!(
            incoming,
            [&LinkEvent::Incoming {
                handle: 7,
                path: "DB0ABC".into(),
                my_call: "DL1XYZ-1".into(),
                connect_text: true,
                radio: None
            }]
        );
        assert!(events.iter().any(|e| matches!(e, LinkEvent::Monitor(m) if m.text == b"cq")));
        assert!(events.contains(&LinkEvent::Disconnected {
            handle: 7,
            reason: Reason::Normal,
            path: None
        }));
        let s = k.0.borrow();
        assert!(s.cmds.contains(&(cmd::SABM_RESP, 7)));
        assert!(s.cmds.contains(&(cmd::KILL_QSO, 7)));
    }

    fn incoming_handles(events: &[LinkEvent]) -> Vec<u16> {
        events
            .iter()
            .filter_map(|e| match e {
                LinkEvent::Incoming { handle, .. } => Some(*handle),
                _ => None,
            })
            .collect()
    }

    fn sabm(s: &mut State, qso: u16, from: &str) {
        s.sabm.insert("DL1XYZ".into(), qso);
        let path = FramePath { src: "DL1XYZ".into(), dest: from.into(), digis: String::new() };
        s.paths.insert(qso, path);
    }

    /// A SABM nobody answered goes away; its number comes again for another station.
    #[test]
    fn reused_sabm_number_is_reported() {
        let k = FakeKernel::default();
        let events = run(k, startup(), vec![None, None, None, None], |n, s| match n {
            0 => sabm(s, 7, "DB0ABC"),
            1 => {
                s.sabm.clear();
                s.paths.clear();
            }
            2 => sabm(s, 7, "DB0XYZ"),
            _ => {}
        });
        assert_eq!(incoming_handles(&events), [7, 7]);
    }

    /// An ignored SABM stays in the kernel and is reported once.
    #[test]
    fn ignored_sabm_is_reported_once() {
        let k = FakeKernel::default();
        let ignore = || Some(LinkCommand::Refuse { handle: 7, how: Refusal::Ignore });
        let script = vec![None, ignore(), None, None, None, ignore(), None];
        let events = run(k.clone(), startup(), script, |n, s| match n {
            0 => sabm(s, 7, "DB0ABC"),
            // the station gives up and tries again later
            3 => s.sabm.clear(),
            4 => sabm(s, 7, "DB0ABC"),
            _ => {}
        });
        assert_eq!(incoming_handles(&events), [7, 7]);
        assert!(k.0.borrow().cmds.is_empty());
    }

    /// The SABM has gone before Paxon's answer arrived: the connection Paxon made ends.
    #[test]
    fn accept_of_a_sabm_that_is_gone() {
        let k = FakeKernel::default();
        let script = vec![None, None, Some(LinkCommand::Accept { handle: 7 }), None];
        let events = run(k.clone(), startup(), script, |n, s| match n {
            0 => sabm(s, 7, "DB0ABC"),
            1 => {
                s.sabm.clear();
                s.paths.clear();
            }
            _ => {}
        });
        let gone = LinkEvent::Disconnected { handle: 7, reason: Reason::LinkFailure, path: None };
        assert_eq!(events.iter().filter(|e| **e == gone).count(), 1);
        assert!(k.0.borrow().cmds.is_empty());

        // still in the kernel's list, but without a frame
        let k = FakeKernel::default();
        let script = vec![None, None, Some(LinkCommand::Accept { handle: 7 })];
        let events = run(k.clone(), startup(), script, |n, s| match n {
            0 => sabm(s, 7, "DB0ABC"),
            1 => s.paths.clear(),
            _ => {}
        });
        assert_eq!(events.iter().filter(|e| **e == gone).count(), 1);
        assert!(k.0.borrow().cmds.is_empty());
    }

    /// An accept for a handle never offered, which the kernel does not know: the connection
    /// Paxon made for it ends. An accept for a link Paxon has already changes nothing. Neither
    /// goes to the kernel.
    #[test]
    fn accept_of_an_unknown_handle() {
        let k = FakeKernel::default();
        {
            let mut s = k.0.borrow_mut();
            s.states.insert(3, 5);
            s.paths.insert(
                3,
                FramePath { src: "DL1XYZ".into(), dest: "DB0ABC".into(), digis: String::new() },
            );
        }
        let mut st = startup();
        st.restored =
            vec![RestoredLink { handle: 3, path: "DB0ABC".into(), my_call: "DL1XYZ".into() }];
        let script =
            vec![Some(LinkCommand::Accept { handle: 9 }), Some(LinkCommand::Accept { handle: 3 })];
        let events = run(k.clone(), st, script, |_, _| {});
        let gone: Vec<_> =
            events.iter().filter(|e| matches!(e, LinkEvent::Disconnected { .. })).collect();
        assert_eq!(
            gone,
            [&LinkEvent::Disconnected { handle: 9, reason: Reason::LinkFailure, path: None }]
        );
        assert!(k.0.borrow().cmds.is_empty());
    }

    /// The kernel is lost while links are polled (the helper died): the device goes into the
    /// error state with the reason, every link fails, and the loop ends.
    #[test]
    fn lost_kernel_fails_the_links() {
        let k = FakeKernel::default();
        let mut st = startup();
        {
            let mut s = k.0.borrow_mut();
            for (qso, dest) in [(3, "DB0ABC"), (4, "DB0XYZ")] {
                s.states.insert(qso, 5);
                let path = FramePath { src: "DL1XYZ".into(), dest: dest.into(), digis: "".into() };
                s.paths.insert(qso, path);
                st.restored.push(RestoredLink {
                    handle: qso,
                    path: dest.into(),
                    my_call: "DL1XYZ".into(),
                });
            }
            // the check of the links and two rounds of polling
            s.stats_left = Some(2 + 2 * 12);
        }
        let (_commands, crx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        let host = FlexHost::new(
            k.clone(),
            st,
            LinkSink::new(move |e| etx.send(e).is_ok()),
            crx,
            Arc::new(StopFlags::default()),
            Timing { poll: Duration::ZERO },
        );
        drop(host.run());
        let events: Vec<LinkEvent> = erx.try_iter().collect();
        let error = LinkEvent::Device(DeviceEvent::Status {
            status: DeviceStatus::Error,
            detail: Detail::Flex(FlexFault::HelperNoAnswer),
        });
        let i = events.iter().position(|e| *e == error).expect("error");
        // the links were polled until then
        assert!(events[..i].iter().any(|e| matches!(e, LinkEvent::LinkStatus { handle: 4, .. })));
        assert!(!events[..i].iter().any(|e| matches!(e, LinkEvent::Disconnected { .. })));
        let failed =
            |handle| LinkEvent::Disconnected { handle, reason: Reason::LinkFailure, path: None };
        assert_eq!(events[i + 1..], [failed(3), failed(4)]);
    }

    #[test]
    fn restored_checked() {
        let k = FakeKernel::default();
        {
            let mut s = k.0.borrow_mut();
            s.states.insert(3, 5);
            s.paths.insert(
                3,
                FramePath { src: "DL1XYZ".into(), dest: "DB0ABC".into(), digis: "1".into() },
            );
        }
        let mut st = startup();
        st.restored = vec![
            RestoredLink { handle: 3, path: "DB0ABC 1".into(), my_call: "DL1XYZ".into() },
            RestoredLink { handle: 4, path: "DB0XYZ".into(), my_call: "DL1XYZ".into() },
        ];
        let events = run(k, st, vec![None], |_, _| {});
        let gone: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                LinkEvent::Disconnected { handle, reason, .. } => Some((*handle, *reason)),
                _ => None,
            })
            .collect();
        assert_eq!(gone, [(4, Reason::LinkFailure)]);
    }

    #[test]
    fn device_thread_ends() {
        let (tx, rx) = mpsc::channel();
        let mut d = FlexnetDevice::open_kernel(
            |_| Ok(SendKernel),
            startup(),
            LinkSink::new(move |e| tx.send(e).is_ok()),
            Timing::default(),
        );
        // wait for Ready
        loop {
            if let LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Ready, .. }) =
                rx.recv_timeout(Duration::from_secs(5)).unwrap()
            {
                break;
            }
        }
        d.close(true);
        let last = rx.try_iter().last();
        assert_eq!(last, Some(LinkEvent::Device(DeviceEvent::Closed)));
    }

    #[test]
    fn real_open_reports() {
        let (tx, rx) = mpsc::channel();
        let mut d = FlexnetDevice::open(startup(), LinkSink::new(move |e| tx.send(e).is_ok()));
        // without FlexNet installed: an error, then the end
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(
            first,
            LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Init, .. })
        ));
        d.close(false);
    }

    /// Other systems than Windows have no FlexNet: the error, the restored links end, then
    /// the device closes.
    #[cfg(not(windows))]
    #[test]
    fn no_flexnet_here() {
        let (tx, rx) = mpsc::channel();
        let startup = Startup {
            restored: vec![RestoredLink {
                handle: 4,
                path: "DB0ABC".into(),
                my_call: "DL1XYZ".into(),
            }],
            ..startup()
        };
        let _d = FlexnetDevice::open(startup, LinkSink::new(move |e| tx.send(e).is_ok()));
        let events: Vec<LinkEvent> =
            std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(5)).ok()).collect();
        assert!(matches!(
            &events[..],
            [
                LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Init, .. }),
                LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, .. }),
                LinkEvent::Disconnected { handle: 4, reason: Reason::LinkFailure, .. },
                LinkEvent::Device(DeviceEvent::Closed),
            ]
        ));
    }

    /// A kernel without links that can move to the device thread.
    struct SendKernel;

    impl Kernel for SendKernel {
        type Frame = ();
        fn version(&mut self) -> String {
            "x".into()
        }
        fn digi(&self) -> bool {
            true
        }
        fn channels(&mut self) -> Vec<(u8, String)> {
            Vec::new()
        }
        fn cmd(&mut self, _: u8, _: u16) {}
        fn stat(&mut self, _: u8, _: u16) -> u16 {
            0
        }
        fn frame_path(&mut self, _: u16) -> Option<FramePath> {
            None
        }
        fn get_i(&mut self, _: u16) -> Option<Vec<u8>> {
            None
        }
        fn ialloc(&mut self, _: u16, _: usize) -> bool {
            false
        }
        fn send_frame(&mut self, _: u16, _: &[u8]) {}
        fn get_sabm(&mut self, _: &str) -> u16 {
            0
        }
        fn send_ui(&mut self, _: &str, _: &str, _: &[u8]) -> bool {
            false
        }
        fn build_frame(&mut self, _: &str, _: &str, _: u8) -> ((), FramePath) {
            ((), FramePath::default())
        }
        fn qso_of(&mut self, _: &mut ()) -> u16 {
            0
        }
        fn connect(&mut self, _: &mut ()) -> u16 {
            0
        }
        fn set_monitor(&mut self, _: bool) {}
        fn monitor_active(&mut self) -> bool {
            false
        }
        fn next_monitor(&mut self) -> Option<KernelMonitor> {
            None
        }
        fn exit(&mut self) {}
    }
}
