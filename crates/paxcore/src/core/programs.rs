//! The servers for other programs ([`config::Programs`]): KISS over TCP and the interface of
//! the AGW Packet Engine. A program (APRS) receives the frames of the frame ports and sends
//! its own, which go out like those of the core: in the monitor, in turn with the core's, with
//! the parameters of the device. The ports have numbers in the order of the devices, the first
//! one 0 in both protocols; with one radio channel chosen there is only that.
//!
//! The radio ports of the link ports (hostmode TNCs, FlexNet) come after those of the frame
//! ports, since they are known only while their device runs. Such a device neither gives nor
//! takes raw frames: a program gets them put together from what the device's monitor tells
//! ([`device_frame`]), and of its own only UI frames of text go out.
//!
//! The connections of the programs at the AGWPE server are in [`super::program_links`].
//!
//! Every server has a thread that waits for programs, every program one that reads and one that
//! writes; what they have to tell comes as [`Input::Program`]. The core never waits for a
//! program: one that does not take its frames is put out.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ax25::{Callsign, Control, Digi, Frame, FrameKind, Supervisory, Unnumbered};
use config::{DeviceKind, ProgramServer};
use devices::agwpe::server::{self as agw, Request};
use devices::hostmode::{FrameType, MonitorFrame, RadioId};
use devices::{agwpe, kiss};
use jiff::civil::DateTime;

use super::program_links::ProgramLink;
use super::{Core, Input, Layer};
use crate::api::{ConnectedProgram, Event, ProgramServerState};
use crate::ids::PortId;
use crate::link::Monitored;

/// How often a server tries again to listen where it could not.
const LISTEN_AGAIN: Duration = Duration::from_secs(5);
/// Programs connected to one server at most.
const MAX_PROGRAMS: usize = 16;
/// Messages waiting for a program at most; one more, and it is put out.
const QUEUE: usize = 1000;
/// Bytes read at a time; the next ones once the core has taken them.
const CHUNK: usize = 4096;
/// How long a program may take nothing before it is put out.
const WRITE_WAIT: Duration = Duration::from_secs(20);
/// The last frames of a program, by which it is told apart from the others when they go out.
const OWN_FRAMES: usize = 64;
/// Frames of a program whose end it is still to be told at most ([`Answer`]).
const ANSWERS: usize = 256;

/// Which of the servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Kiss,
    Agwpe,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Kiss => "KISS",
            Kind::Agwpe => "AGWPE",
        }
    }
}

/// What the threads of the servers have to tell.
pub(crate) enum ProgramEvent {
    /// A program has connected to the server listening as `listener`.
    Accepted {
        kind: Kind,
        listener: u64,
        stream: TcpStream,
        peer: SocketAddr,
    },
    Data {
        program: u64,
        data: Vec<u8>,
    },
    Gone {
        program: u64,
    },
}

/// The servers with their programs.
pub(super) struct Programs {
    pub(super) kiss: Server,
    pub(super) agwpe: Server,
    /// The connections of the programs at the AGWPE server.
    pub(super) links: Vec<ProgramLink>,
    /// The ports have been told what programs want ([`Core::sync_program_sides`]).
    pub(super) sided: bool,
    /// The number of the last listener or program.
    last: u64,
}

pub(super) struct Server {
    kind: Kind,
    pub(super) settings: ProgramServer,
    listening: Option<Listening>,
    /// Why it does not listen.
    error: String,
    /// A device of Paxon itself connects to this port.
    device_port: bool,
    /// When it tries again.
    again: Option<Instant>,
    pub(super) programs: Vec<Program>,
}

/// A radio channel of a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Radio {
    /// The place of its port in the list of the ports.
    pub(super) at: usize,
    /// The radio port of a device; a frame port is one itself.
    pub(super) radio: Option<RadioId>,
    name: String,
}

impl Radio {
    /// Whether what the device reports of its radio port `port` is of this one.
    fn hears(&self, port: u8) -> bool {
        self.radio.and_then(RadioId::number).is_none_or(|n| n == port)
    }
}

/// The thread that waits for programs; dropped, it has ended and the port is free.
struct Listening {
    number: u64,
    at: SocketAddr,
    end: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.end.store(true, Ordering::SeqCst);
        // wakes it to see that it is to end
        let at = SocketAddr::from((Ipv4Addr::LOCALHOST, self.at.port()));
        if TcpStream::connect_timeout(&at, Duration::from_secs(1)).is_ok()
            && let Some(t) = self.thread.take()
        {
            let _ = t.join();
        }
    }
}

/// A program connected; dropped, the connection is broken off and its threads end.
pub(super) struct Program {
    pub(super) number: u64,
    peer: SocketAddr,
    stream: Arc<TcpStream>,
    out: SyncSender<Vec<u8>>,
    unsent: Arc<Unsent>,
    /// Tells its reader that the core has taken the last bytes.
    taken: Sender<()>,
    /// Its reader waits for that.
    reads: bool,
    side: Side,
    /// The calls it has registered.
    pub(super) calls: Vec<Callsign>,
    /// Its last frames not yet seen going out.
    own: VecDeque<(PortId, Frame)>,
    /// Its frames whose end it wants to be told, and that have not gone out yet.
    answers: Vec<Answer>,
}

/// A frame of a KISS program with an ID ([`kiss::CMD_ACK_DATA`]).
struct Answer {
    port: PortId,
    /// The port and the ID as the program has them.
    kiss_port: u8,
    id: [u8; 2],
    /// The place of the frame among those of the port; None: the device has its own layer 2
    /// and does not tell.
    mark: Option<ax25::Mark>,
}

/// The messages for a program its writer has not sent yet.
#[derive(Default)]
struct Unsent {
    count: AtomicUsize,
    /// A connection waits until they have gone.
    awaited: AtomicBool,
}

enum Side {
    Kiss(kiss::ServerDecoder),
    Agwpe(agwpe::server::Session),
}

impl Drop for Program {
    fn drop(&mut self) {
        shut_down(&self.stream);
    }
}

/// Ends the connection: first what goes out, so that the program reads an orderly end.
fn shut_down(stream: &TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.shutdown(Shutdown::Read);
}

impl Program {
    /// Sends it a message; false: it does not take what is sent, and is to be put out.
    fn send(&self, data: Vec<u8>) -> bool {
        self.unsent.count.fetch_add(1, Ordering::SeqCst);
        self.out.try_send(data).is_ok()
    }

    /// The messages not sent yet. With `limit` of them the core is woken once they have gone.
    pub(super) fn waiting(&self, limit: usize) -> usize {
        let count = || self.unsent.count.load(Ordering::SeqCst);
        if count() >= limit {
            self.unsent.awaited.store(true, Ordering::SeqCst);
        }
        // (they may have gone since)
        count()
    }

    /// It wants frames, raw or in the monitor.
    pub(super) fn wants_frames(&self) -> bool {
        match &self.side {
            Side::Kiss(_) => true,
            Side::Agwpe(s) => s.wants_raw() || s.wants_monitor(),
        }
    }

    /// Whether `frame`, going out on `port`, is one it has sent itself; it is forgotten then.
    fn is_own(&mut self, port: PortId, frame: &Frame) -> bool {
        // (a DAMA master may have marked it, a device chooses poll and command itself)
        let calls = |f: &Frame| f.via.iter().map(|d| d.call).collect::<Vec<_>>();
        let same = |(p, f): &(PortId, Frame)| {
            *p == port
                && (f.src, f.dest, f.control, f.pid)
                    == (frame.src, frame.dest, frame.control, frame.pid)
                && f.info == frame.info
                && calls(f) == calls(frame)
        };
        let found = self.own.iter().position(same);
        found.is_some_and(|i| self.own.remove(i).is_some())
    }
}

impl Default for Programs {
    fn default() -> Programs {
        let off = config::Programs::default();
        Programs {
            kiss: Server::new(Kind::Kiss, off.kiss),
            agwpe: Server::new(Kind::Agwpe, off.agwpe),
            links: Vec::new(),
            sided: false,
            last: 0,
        }
    }
}

impl Programs {
    fn server(&mut self, kind: Kind) -> &mut Server {
        match kind {
            Kind::Kiss => &mut self.kiss,
            Kind::Agwpe => &mut self.agwpe,
        }
    }

    fn servers(&mut self) -> [&mut Server; 2] {
        [&mut self.kiss, &mut self.agwpe]
    }

    fn number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// When a server is to try again.
    pub(super) fn again(&self) -> Option<Instant> {
        [&self.kiss, &self.agwpe].into_iter().filter_map(|s| s.again).min()
    }

    /// Ends the servers and the connections of their programs.
    pub(super) fn end(&mut self) {
        *self = Programs { last: self.last, ..Programs::default() };
    }
}

impl Server {
    fn new(kind: Kind, settings: ProgramServer) -> Server {
        Server {
            kind,
            settings,
            listening: None,
            error: String::new(),
            device_port: false,
            again: None,
            programs: Vec::new(),
        }
    }

    /// Where it is to listen; None: it is off.
    fn address(&self) -> Option<SocketAddr> {
        let s = &self.settings;
        let port = u16::try_from(s.port).ok().filter(|_| s.on)?;
        let ip = if s.network { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
        Some((ip, port).into())
    }

    /// Ends it with the connections of its programs.
    fn stop(&mut self) {
        self.programs.clear();
        self.listening = None;
        self.error.clear();
        self.again = None;
    }

    fn set(&mut self, settings: ProgramServer, now: Instant) {
        let before = self.address();
        self.settings = settings;
        let Server { settings, programs, .. } = self;
        programs.retain(|p| settings.allows(p.peer.ip()));
        if self.address() != before {
            self.stop();
            self.again = self.address().map(|_| now);
        }
    }

    /// Listens at `at`; Err: why it cannot.
    fn listen(&mut self, at: SocketAddr, number: u64, tx: &Sender<Input>) -> std::io::Result<()> {
        let listener = TcpListener::bind(at)?;
        let at = listener.local_addr()?;
        let end = Arc::new(AtomicBool::new(false));
        let (kind, flag, tx) = (self.kind, end.clone(), tx.clone());
        let thread = std::thread::Builder::new()
            .name("program-server".into())
            .spawn(move || accept(kind, number, &listener, &flag, &tx))?;
        self.listening = Some(Listening { number, at, end, thread: Some(thread) });
        Ok(())
    }

    fn state(&self, radios: Vec<String>, links: &[ProgramLink]) -> ProgramServerState {
        let program = |p: &Program| ConnectedProgram {
            address: p.peer.to_string(),
            links: links.iter().filter(|l| l.program == p.number).map(|l| l.text()).collect(),
        };
        ProgramServerState {
            listen: self.address().map(|a| a.to_string()).unwrap_or_default(),
            listening: self.listening.is_some(),
            error: self.error.clone(),
            device_port: self.device_port,
            programs: self.programs.iter().map(program).collect(),
            radios,
        }
    }
}

/// Waits for programs.
fn accept(kind: Kind, number: u64, l: &TcpListener, end: &AtomicBool, tx: &Sender<Input>) {
    loop {
        let accepted = l.accept();
        if end.load(Ordering::SeqCst) {
            return;
        }
        match accepted {
            Ok((stream, peer)) => {
                let event = ProgramEvent::Accepted { kind, listener: number, stream, peer };
                if tx.send(Input::Program(event)).is_err() {
                    return;
                }
            }
            // (one that has gone again, or too many open files)
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Reads from a program until its end.
fn read(number: u64, mut stream: &TcpStream, taken: &Receiver<()>, tx: &Sender<Input>) {
    let mut buffer = vec![0; CHUNK];
    loop {
        let n = match stream.read(&mut buffer) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        let data = buffer[..n].to_vec();
        let sent = tx.send(Input::Program(ProgramEvent::Data { program: number, data }));
        if sent.is_err() || taken.recv().is_err() {
            return;
        }
    }
    let _ = tx.send(Input::Program(ProgramEvent::Gone { program: number }));
}

fn write(mut stream: &TcpStream, out: &Receiver<Vec<u8>>, unsent: &Unsent, tx: &Sender<Input>) {
    while let Ok(data) = out.recv() {
        if stream.write_all(&data).is_err() {
            break;
        }
        let last = unsent.count.fetch_sub(1, Ordering::SeqCst) == 1;
        if last && unsent.awaited.swap(false, Ordering::SeqCst) {
            let _ = tx.send(Input::Wake);
        }
    }
    // (its reader reads the end of it)
    shut_down(stream);
}

/// Whether the device `kind` connects to the port `port` of this computer: a server for other
/// programs does not listen there.
pub fn connects_to(kind: &DeviceKind, port: u32) -> bool {
    let (host, its) = match kind {
        DeviceKind::Direwolf(d) => (&d.host, d.port),
        DeviceKind::Agwpe(a) => (&a.host, a.port),
        _ => return false,
    };
    let host = host.trim();
    let here = host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
    here && its == port
}

/// A frame as a device has told it for the monitor, put together again; None: the device does
/// not tell enough of it (FRMR, XID), or nonsense.
pub(super) fn device_frame(m: &MonitorFrame) -> Option<Frame> {
    let digis: Vec<&str> = m.digis.split_whitespace().collect();
    // (the star is behind the last one that has repeated it)
    let repeated = digis.iter().rposition(|d| d.ends_with('*')).map_or(0, |i| i + 1);
    let digi = |(i, d): (usize, &&str)| {
        Some(Digi { call: Callsign::parse(d.trim_end_matches('*'))?, repeated: i < repeated })
    };
    let (nr, ns) = (m.rx_seq & 7, m.tx_seq & 7);
    let s = |kind| Control::S { kind, nr };
    let control = match m.kind {
        FrameType::I => Control::I { ns, nr },
        FrameType::Ui => Control::U(Unnumbered::Ui),
        FrameType::Rr => s(Supervisory::Rr),
        FrameType::Rnr => s(Supervisory::Rnr),
        FrameType::Rej => s(Supervisory::Rej),
        FrameType::Sabm => Control::U(Unnumbered::Sabm),
        FrameType::Disc => Control::U(Unnumbered::Disc),
        FrameType::Dm => Control::U(Unnumbered::Dm),
        FrameType::Ua => Control::U(Unnumbered::Ua),
        _ => return None,
    };
    let with_info = matches!(m.kind, FrameType::I | FrameType::Ui);
    Some(Frame {
        src: Callsign::parse(&m.src)?,
        dest: Callsign::parse(&m.dest)?,
        via: digis.iter().enumerate().map(digi).collect::<Option<_>>()?,
        control,
        cmd: m.command,
        pf: m.poll_final,
        v2: true,
        dama: m.dama,
        pid: if with_info { m.pid } else { 0 },
        info: if with_info { m.text.clone() } else { Vec::new() },
        ..Frame::default()
    })
}

fn stamp(t: DateTime) -> agw::Stamp {
    let part = |n: i8| u16::try_from(n).unwrap_or_default();
    agw::Stamp {
        year: u16::try_from(t.year()).unwrap_or_default(),
        month: part(t.month()),
        weekday: part(t.weekday().to_sunday_zero_offset()),
        day: part(t.day()),
        hour: part(t.hour()),
        minute: part(t.minute()),
        second: part(t.second()),
    }
}

impl Core {
    /// The settings have these servers now.
    pub(super) fn set_programs(&mut self, settings: config::Programs) {
        let now = self.now.at;
        self.programs.kiss.set(settings.kiss, now);
        self.programs.agwpe.set(settings.agwpe, now);
        self.run_programs();
    }

    /// The servers listen as far as they can: tried again until it works. A port to which a
    /// device of Paxon connects stays free for the program that serves it: else the device
    /// would find Paxon itself there.
    pub(super) fn run_programs(&mut self) {
        let now = self.now.at;
        let Core { programs, kinds, input_tx, events, .. } = self;
        let mut number = programs.last;
        for s in programs.servers() {
            let port = s.settings.port;
            let device = s.settings.on && kinds.values().any(|k| connects_to(k, port));
            if device != s.device_port {
                s.device_port = device;
                s.stop();
                s.again = (!device && s.settings.on).then_some(now);
            }
            if s.device_port || !s.again.is_some_and(|t| now >= t) {
                continue;
            }
            s.again = None;
            let Some(at) = s.address() else { continue };
            number += 1;
            match s.listen(at, number, input_tx) {
                Ok(()) => s.error.clear(),
                Err(e) => {
                    let error = e.to_string();
                    // (said once, not at every try)
                    if s.error != error {
                        let text = format!("{} server at {at}: {error}", s.kind.name());
                        events.push(Event::LogError { text });
                    }
                    s.error = error;
                    s.again = Some(now + LISTEN_AGAIN);
                }
            }
        }
        programs.last = number;
        self.end_orphans();
        self.sync_program_sides();
        self.programs_go_on();
    }

    /// The programs whose bytes have been taken may send more, as long as their connections
    /// have room.
    fn programs_go_on(&mut self) {
        for kind in [Kind::Kiss, Kind::Agwpe] {
            for i in 0..self.programs.server(kind).programs.len() {
                let p = &self.programs.server(kind).programs[i];
                let (number, waits) = (p.number, p.reads);
                if waits && self.takes_more(number) {
                    let p = &mut self.programs.server(kind).programs[i];
                    p.reads = false;
                    let _ = p.taken.send(());
                }
            }
        }
    }

    /// The radio channels of a server with the channel `radio` (empty: all) in the order of
    /// their numbers.
    pub(super) fn program_radios(&self, radio: &str) -> Vec<Radio> {
        let mut all: Vec<Radio> = Vec::new();
        for (at, p) in self.ports.iter().enumerate().filter(|(_, p)| !self.is_lent(p.no)) {
            match &p.layer {
                Layer::Frame(_) => {
                    let info = self.port_info(at);
                    let is = |i: &crate::port::PortInfo| i.id == radio || i.node_id() == radio;
                    if radio.is_empty() || info.as_ref().is_some_and(is) {
                        let name = info.map(|i| i.name).unwrap_or_default();
                        all.push(Radio { at, radio: None, name });
                    }
                }
                Layer::Device(d) => {
                    let ports = d.radio_ports().iter().filter(|r| {
                        // (no AX.25 there)
                        r.handle != RadioId::PACTOR && (radio.is_empty() || r.id == radio)
                    });
                    all.extend(ports.map(|r| Radio {
                        at,
                        radio: Some(r.handle),
                        name: r.name.clone(),
                    }));
                }
                Layer::Node(_) => {}
            }
        }
        // (the settings may have the devices in another order than they were added)
        let place = |r: &Radio| {
            let no = self.ports[r.at].no;
            (r.radio.is_some(), self.device_numbers.get(&no).copied().unwrap_or(no.0), no)
        };
        all.sort_by_key(place);
        all
    }

    /// What the port tells about itself, or will once it is open.
    fn port_info(&self, i: usize) -> Option<crate::port::PortInfo> {
        self.info_of(&self.ports[i])
    }

    /// How the servers stand: KISS and AGWPE.
    pub(super) fn program_states(&self) -> (ProgramServerState, ProgramServerState) {
        let state = |s: &Server| {
            let radios = self.program_radios(&s.settings.radio);
            s.state(radios.into_iter().map(|r| r.name).collect(), &self.programs.links)
        };
        (state(&self.programs.kiss), state(&self.programs.agwpe))
    }

    pub(super) fn program_event(&mut self, event: ProgramEvent) {
        match event {
            ProgramEvent::Accepted { kind, listener, stream, peer } => {
                self.program_there(kind, listener, stream, peer)
            }
            ProgramEvent::Data { program, data } => self.program_data(program, &data),
            ProgramEvent::Gone { program } => self.put_out(program),
        }
    }

    fn put_out(&mut self, program: u64) {
        for s in self.programs.servers() {
            s.programs.retain(|p| p.number != program);
        }
        self.end_orphans();
    }

    /// Sends a message to a program at the AGWPE server.
    pub(super) fn tell_program(&mut self, program: u64, message: Vec<u8>) {
        let p = self.programs.agwpe.programs.iter().find(|p| p.number == program);
        if p.is_some_and(|p| !p.send(message)) {
            self.put_out(program);
        }
    }

    /// A program has connected (dropped again, if it is one too many or its server has ended).
    fn program_there(&mut self, kind: Kind, listener: u64, stream: TcpStream, peer: SocketAddr) {
        let number = self.programs.number();
        let tx = self.input_tx.clone();
        let s = self.programs.server(kind);
        let current = s.listening.as_ref().is_some_and(|l| l.number == listener);
        if !current || s.programs.len() >= MAX_PROGRAMS || !s.settings.allows(peer.ip()) {
            return;
        }
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(WRITE_WAIT));
        let stream = Arc::new(stream);
        let (out, waiting) = sync_channel(QUEUE);
        let (taken, more) = channel();
        let side = match kind {
            Kind::Kiss => Side::Kiss(kiss::ServerDecoder::default()),
            Kind::Agwpe => Side::Agwpe(agwpe::server::Session::default()),
        };
        // (dropped, it ends the threads there are)
        let program = Program {
            number,
            peer,
            stream,
            out,
            unsent: Arc::default(),
            taken,
            reads: false,
            side,
            calls: Vec::new(),
            own: VecDeque::new(),
            answers: Vec::new(),
        };
        let (a, b) = (program.stream.clone(), program.stream.clone());
        let (unsent, wake) = (program.unsent.clone(), tx.clone());
        let thread = |name: &str| std::thread::Builder::new().name(name.into());
        let send = move || write(&a, &waiting, &unsent, &wake);
        let running = thread("program-send").spawn(send).is_ok()
            && thread("program-read").spawn(move || read(number, &b, &more, &tx)).is_ok();
        if running {
            s.programs.push(program);
        }
    }

    /// Tells the programs which of their frames have gone out ([`kiss::CMD_ACK_DATA`]): as the
    /// device says, else as reckoned from their length. Nothing about those of a port that has
    /// gone or stopped meanwhile.
    pub(super) fn answer_programs(&mut self) {
        let Core { programs, ports, .. } = self;
        let running = |a: &Answer| ports.iter().find(|p| p.no == a.port && p.running);
        let is_out = |a: &Answer| {
            running(a).is_some_and(|p| match (&p.layer, a.mark) {
                (Layer::Frame(f), Some(mark)) => f.is_out(mark),
                _ => true,
            })
        };
        programs.kiss.programs.retain_mut(|p| {
            let answers = std::mem::take(&mut p.answers);
            let (out, left): (Vec<_>, Vec<_>) = answers.into_iter().partition(is_out);
            p.answers = left;
            p.answers.retain(|a| running(a).is_some());
            out.iter().all(|a| p.send(kiss::encode_ack(a.kiss_port, a.id, &[])))
        });
    }

    /// The time until a program can be told of a frame.
    pub(super) fn answer_timer(&self) -> Option<Duration> {
        let answers = self.programs.kiss.programs.iter().flat_map(|p| &p.answers);
        let left = answers.filter_map(|a| {
            let port = self.ports.iter().find(|p| p.no == a.port)?;
            match (&port.layer, a.mark) {
                (Layer::Frame(f), Some(mark)) => Some(f.engine.until_out(mark)).filter(|&t| t > 0),
                _ => None,
            }
        });
        left.min().map(|ms| Duration::from_millis(ms.into()))
    }

    /// Bytes of a program.
    fn program_data(&mut self, number: u64, data: &[u8]) {
        let find = |s: &Server| s.programs.iter().position(|p| p.number == number);
        let (kind, i) = match (find(&self.programs.kiss), find(&self.programs.agwpe)) {
            (Some(i), _) => (Kind::Kiss, i),
            (_, Some(i)) => (Kind::Agwpe, i),
            _ => return,
        };
        let radio = self.programs.server(kind).settings.radio.clone();
        let radios = self.program_radios(&radio);
        let p = &mut self.programs.server(kind).programs[i];
        p.reads = true;
        let requests = match &mut p.side {
            Side::Kiss(d) => {
                let mut frames = Vec::new();
                d.input(data, |port, id, frame| frames.push((port, id, frame)));
                for (kiss_port, id, frame) in frames {
                    let Some(r) = radios.get(usize::from(kiss_port)) else { continue };
                    let Some(mark) = self.program_frame(kind, number, r, frame) else { continue };
                    let port = self.ports[r.at].no;
                    let answer = id.map(|id| Answer { port, kiss_port, id, mark });
                    let p = &mut self.programs.kiss.programs[i];
                    p.answers.extend(answer.filter(|_| p.answers.len() < ANSWERS));
                }
                Vec::new()
            }
            Side::Agwpe(s) => {
                let names: Vec<String> = radios.iter().map(|r| r.name.clone()).collect();
                match s.input(data, &names) {
                    Ok(requests) => requests,
                    Err(agwpe::OutOfStep) => return self.put_out(number),
                }
            }
        };
        for r in requests {
            self.program_request(kind, number, &radios, r);
        }
        self.programs_go_on();
    }

    fn program_request(&mut self, kind: Kind, number: u64, radios: &[Radio], request: Request) {
        let at = |port: u8| radios.get(usize::from(port));
        match request {
            Request::Answer(a) => self.tell_program(number, a),
            Request::Frame { port, frame } => {
                if let Some(r) = at(port) {
                    self.program_frame(kind, number, r, frame);
                }
            }
            // many programs register their call and send nothing until that was a success: a
            // call of Paxon itself is one, too, its connects stay Paxon's
            Request::Register { port, call, name } => {
                let well = call.is_some_and(|c| self.register_call(number, c));
                self.tell_program(number, agw::registered(port, &name, well));
            }
            Request::Unregister { call } => {
                let programs = &mut self.programs.agwpe.programs;
                if let Some(p) = programs.iter_mut().find(|p| p.number == number) {
                    p.calls.retain(|c| *c != call);
                }
            }
            Request::Connect { link, via, pid } => {
                let radio = at(link.port).cloned();
                self.program_connect(number, radio, link, via, pid);
            }
            Request::Data { link, pid, data } => self.program_link_data(number, &link, pid, data),
            Request::Disconnect { link } => self.program_disconnect(number, link),
            Request::Waiting { link } => {
                let frames = self.waiting_for(number, &link);
                self.tell_program(number, agw::waiting(&link, frames));
            }
            Request::WaitingOn { port } => {
                let frames = at(port).map_or(0, |r| self.waiting_on(r));
                self.tell_program(number, agw::waiting_on(port, frames));
            }
            Request::PortState { port } => {
                let links = at(port).map_or(0, |r| self.links_on(r));
                self.tell_program(number, agw::port_state(port, links));
            }
            Request::Heard { port } => {
                let stations = at(port).map_or(Vec::new(), |r| {
                    let radio = r.radio.and_then(RadioId::number);
                    self.heard.on(self.ports[r.at].no, radio, agw::HEARD_COUNT)
                });
                let heard = |(call, first, last)| agw::Heard {
                    call,
                    first: stamp(first),
                    last: stamp(last),
                };
                let stations: Vec<agw::Heard> = stations.into_iter().map(heard).collect();
                self.tell_program(number, agw::heard(port, &stations));
            }
        }
    }

    /// A frame of a program for the radio channel `radio`: out with those of the core. On a
    /// port that does not run it is dropped, as a TNC without a radio does (None). Returns the
    /// place of the frame among those of the port, for one that has a layer 2 here.
    fn program_frame(
        &mut self,
        kind: Kind,
        number: u64,
        radio: &Radio,
        mut raw: Vec<u8>,
    ) -> Option<Option<ax25::Mark>> {
        let pi = radio.at;
        if raw.len() < 15 || !self.ports[pi].running {
            return None;
        }
        // the mark of a DAMA master (the bit clear), which not every program knows to set: the
        // stations would take the program for one
        raw[13] |= 0x20;
        let frame = Frame::decode(&raw)?;
        let no = self.ports[pi].no;
        let programs = &mut self.programs.server(kind).programs;
        let p = programs.iter_mut().find(|p| p.number == number)?;
        let mut own = |frame| {
            if p.own.len() == OWN_FRAMES {
                p.own.pop_front();
            }
            p.own.push_back((no, frame));
        };
        match &mut self.ports[pi].layer {
            Layer::Frame(f) => {
                own(frame);
                f.engine.send_frame(raw);
                Some(Some(f.engine.mark()))
            }
            // UI frames of text; the device cannot send one on for a digipeater
            Layer::Device(_)
                if frame.kind() == FrameKind::UI
                    && frame.pid == ax25::PID_TEXT
                    && !frame.info.is_empty()
                    && !frame.via.iter().any(|d| d.repeated) =>
            {
                let calls = std::iter::once(frame.dest).chain(frame.via.iter().map(|d| d.call));
                let path: Vec<String> = calls.map(|c| c.to_string()).collect();
                let (my, info) = (frame.src.to_string(), frame.info.clone());
                own(frame);
                self.ports[pi].layer().send_ui(radio.radio, &my, &path.join(" "), &info);
                Some(None)
            }
            Layer::Device(_) | Layer::Node(_) => None,
        }
    }

    /// A frame of the port `port`, received or going out: to the programs that want it.
    pub(super) fn frame_to_programs(&mut self, port: PortId, m: &Monitored) {
        if self.programs.servers().iter().all(|s| s.programs.is_empty()) {
            return;
        }
        let of_device;
        let (frame, sent, heard_on) = match m {
            Monitored::Frame { frame, sent } => (frame, *sent, None),
            Monitored::Device(m) => {
                let Some(f) = device_frame(m) else { return };
                of_device = f;
                (&of_device, m.sent, Some(m.port))
            }
        };
        let wall = self.now.wall;
        let part = |n: i8| u8::try_from(n).unwrap_or_default();
        let time = (part(wall.hour()), part(wall.minute()), part(wall.second()));
        for kind in [Kind::Kiss, Kind::Agwpe] {
            let s = self.programs.server(kind);
            if s.programs.is_empty() {
                continue;
            }
            let (radio, with_sent) = (s.settings.radio.clone(), s.settings.sent);
            let here = |r: &Radio| {
                self.ports[r.at].no == port && heard_on.is_none_or(|port| r.hears(port))
            };
            let place = self.program_radios(&radio).iter().position(here);
            // (a KISS port is a number up to 15)
            let limit = if kind == Kind::Kiss { 15 } else { 255 };
            let Some(no) = place.and_then(|i| u8::try_from(i).ok()).filter(|&no| no <= limit)
            else {
                continue;
            };
            self.programs.server(kind).programs.retain_mut(|p| {
                let own = sent && p.is_own(port, frame);
                let data = match &p.side {
                    Side::Kiss(_) if sent && (own || !with_sent) => Vec::new(),
                    Side::Kiss(_) => kiss::encode(no, kiss::CMD_DATA, &frame.encode()),
                    // (its monitor shows what goes out, its own as well)
                    Side::Agwpe(a) => a.frame(no, frame, sent, with_sent && !own, time),
                };
                data.is_empty() || p.send(data)
            });
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::api::{Command, RequestId, Settings};
    use crate::ext::NoExtensions;
    use crate::port::LoopbackPort;
    use crate::testing::{TestCore, TestNet};

    const SECOND: Duration = Duration::from_secs(1);

    /// A core with two ports, whose other ends are the ports of a second one.
    pub(crate) struct Two {
        pub(crate) net: TestNet,
        pub(crate) here: TestCore,
        pub(crate) there: TestCore,
    }

    pub(crate) fn two() -> Two {
        let net = TestNet::new();
        let core = || net.core(Settings::default(), Arc::new(NoExtensions));
        let (here, there) = (core(), core());
        for n in [1, 2] {
            let (a, b, _) = LoopbackPort::pair(&format!("A{n}"), &format!("B{n}"));
            for (c, end) in [(&here, a), (&there, b)] {
                let params = ax25::Params::default();
                c.send(c.devices().add_port(PortId(n), Box::new(end), params, vec![]));
            }
        }
        net.settle();
        Two { net, here, there }
    }

    /// A port that is free now.
    pub(crate) fn free_port() -> u32 {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port().into()
    }

    pub(crate) fn server(port: u32) -> ProgramServer {
        ProgramServer { on: true, port, ..Default::default() }
    }

    pub(crate) fn states(c: &TestCore) -> (ProgramServerState, ProgramServerState) {
        c.send(Command::ProgramServers { request: RequestId(1) });
        let found = c.take_events().into_iter().find_map(|e| match e {
            Event::ProgramServers { kiss, agwpe, .. } => Some((kiss, agwpe)),
            _ => None,
        });
        found.expect("an answer")
    }

    /// Lets the net run until `done`: the programs are on real sockets, their bytes take a
    /// moment of real time.
    pub(crate) fn wait(net: &TestNet, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "nothing has come");
            // (a link needs time for its acknowledgements)
            net.advance(Duration::from_millis(250));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub(crate) fn connect(t: &Two, port: u32) -> TcpStream {
        let count = |t: &Two| {
            let (k, a) = states(&t.here);
            k.programs.len() + a.programs.len()
        };
        let before = count(t);
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, port as u16)).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        wait(&t.net, || count(t) > before);
        s
    }

    /// The next bytes for a program, `n` of them.
    pub(crate) fn read_from(net: &TestNet, mut s: &TcpStream, n: usize) -> Vec<u8> {
        let mut got = Vec::new();
        wait(net, || {
            let mut buffer = vec![0; n - got.len()];
            if let Ok(k) = s.read(&mut buffer) {
                got.extend_from_slice(&buffer[..k]);
            }
            got.len() == n
        });
        got
    }

    pub(crate) fn position(from: &str) -> Vec<u8> {
        let call = |s: &str| ax25::Callsign::parse(s).unwrap();
        Frame {
            src: call(from),
            dest: call("APRS"),
            control: ax25::Control::U(ax25::Unnumbered::Ui),
            v2: true,
            cmd: true,
            pid: ax25::PID_TEXT,
            info: b"!5045.00N/00838.00E>".to_vec(),
            ..Frame::default()
        }
        .encode()
    }

    /// The frames a core has received and sent: port, whether sent, and the frame.
    pub(crate) fn frames(c: &TestCore) -> Vec<(u32, bool, Vec<u8>)> {
        c.send(Command::Frames { request: RequestId(2), after: Some(0) });
        let found = c.take_events().into_iter().find_map(|e| match e {
            Event::Frames { frames, .. } => Some(frames),
            _ => None,
        });
        found.unwrap().into_iter().map(|f| (f.port.0, f.sent, f.data)).collect()
    }

    pub(crate) fn send(c: &TestCore, port: u32, frame: &[u8]) {
        let frame = frame.to_vec();
        c.with_core(|c| {
            let i = c.port_index(PortId(port)).unwrap();
            c.ports[i].frame().unwrap().engine.send_frame(frame);
        });
    }

    /// Two programs at the KISS server: each receives what comes in on both ports, with the
    /// number of the port, sends on them, and gets what the others send only if asked for.
    #[test]
    fn programs_over_kiss() {
        let t = two();
        let port = free_port();
        let set = |sent, radio: &str| {
            let kiss = ProgramServer { sent, radio: radio.into(), ..server(port) };
            t.here.with_core(|c| c.set_programs(config::Programs { kiss, ..Default::default() }));
        };
        assert_eq!(
            states(&t.here).0,
            ProgramServerState {
                radios: vec!["Loopback A1".into(), "Loopback A2".into()],
                ..Default::default()
            }
        );
        set(false, "");
        let (k, a) = states(&t.here);
        assert!(k.listening && k.listen == format!("127.0.0.1:{port}") && !a.listening);
        let (one, two) = (connect(&t, port), connect(&t, port));
        // received
        send(&t.there, 2, &position("DL1ABC"));
        let heard = kiss::encode(1, 0, &position("DL1ABC"));
        assert_eq!(read_from(&t.net, &one, heard.len()), heard);
        assert_eq!(read_from(&t.net, &two, heard.len()), heard);
        // sent: on the air, in the core's own list, not back to anybody
        (&one).write_all(&kiss::encode(0, 0, &position("DL1ONE"))).unwrap();
        wait(&t.net, || frames(&t.there).contains(&(1, false, position("DL1ONE"))));
        assert!(frames(&t.here).contains(&(1, true, position("DL1ONE"))));
        // no frame, no such port: nothing happens
        (&one).write_all(&kiss::encode(0, 0, b"no frame at all, this")).unwrap();
        (&one).write_all(&kiss::encode(7, 0, &position("DL1ONE"))).unwrap();
        // the frames of the others as well, not the own ones; the programs stay connected
        set(true, "");
        (&one).write_all(&kiss::encode(0, 0, &position("DL2ONE"))).unwrap();
        let other = kiss::encode(0, 0, &position("DL2ONE"));
        assert_eq!(read_from(&t.net, &two, other.len()), other);
        send(&t.here, 1, &position("DL1OWN"));
        let own = kiss::encode(0, 0, &position("DL1OWN"));
        assert_eq!(read_from(&t.net, &one, own.len()), own);
        assert_eq!(read_from(&t.net, &two, own.len()), own);
        // one radio channel alone has the number 0
        set(false, "LOOPA2");
        send(&t.there, 1, &position("DL3ABC"));
        send(&t.there, 2, &position("DL4ABC"));
        let heard = kiss::encode(0, 0, &position("DL4ABC"));
        assert_eq!(read_from(&t.net, &one, heard.len()), heard);
        // one goes, the server ends: the other reads the end
        drop(one);
        wait(&t.net, || states(&t.here).0.programs.len() == 1);
        t.here.with_core(|c| c.set_programs(config::Programs::default()));
        wait(&t.net, || matches!((&two).read(&mut [0; 999]), Ok(0)));
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port as u16)).is_ok(), "the port is free");
    }

    /// A program that sends with ACKMODE is told of each frame once it has gone out: as the
    /// device tells, or as reckoned.
    #[test]
    fn a_program_is_told_when_its_frame_has_gone_out() {
        let t = two();
        let port = free_port();
        let kiss = server(port);
        t.here.with_core(|c| c.set_programs(config::Programs { kiss, ..Default::default() }));
        let one = connect(&t, port);
        let send = |port, id: u8, frame: &[u8]| {
            (&one).write_all(&kiss::encode_ack(port, [id, 0xC0], frame)).unwrap();
        };
        // (no frame, and no such port: no answer)
        send(0, 1, b"no frame at all, this");
        send(7, 2, &position("DL1ONE"));
        send(1, 3, &position("DL1ONE"));
        let answer = kiss::encode_ack(1, [3, 0xC0], &[]);
        assert_eq!(read_from(&t.net, &one, answer.len()), answer);
        assert!(frames(&t.there).contains(&(2, false, position("DL1ONE"))));

        // the TNC tells
        let told = |what| {
            t.here.with_core(|c| {
                let now = c.time();
                c.ports[0].frame().unwrap().frames_out(what, now);
            });
        };
        told(devices::FramesOut::Begin);
        send(0, 4, &position("DL1ONE"));
        send(0, 5, &position("DL1TWO"));
        wait(&t.net, || frames(&t.there).contains(&(1, false, position("DL1TWO"))));
        for id in [4, 5] {
            t.net.advance(SECOND);
            let mut s = &one;
            assert!(s.read(&mut [0; 9]).is_err(), "nothing yet");
            told(devices::FramesOut::Sent(1));
            let answer = kiss::encode_ack(0, [id, 0xC0], &[]);
            assert_eq!(read_from(&t.net, &one, answer.len()), answer);
        }
        // the port goes before the frame has gone out: nothing is told
        send(0, 6, &position("DL1SIX"));
        wait(&t.net, || frames(&t.there).contains(&(1, false, position("DL1SIX"))));
        t.here.send(Command::RemovePort { port: PortId(1) });
        t.net.advance(SECOND);
        let mut s = &one;
        assert!(s.read(&mut [0; 9]).is_err(), "not sent, not told");
    }

    /// A frame without the reserved bits set does not make its program a DAMA master.
    #[test]
    fn a_program_is_no_dama_master() {
        let t = two();
        let port = free_port();
        let kiss = server(port);
        t.here.with_core(|c| c.set_programs(config::Programs { kiss, ..Default::default() }));
        let one = connect(&t, port);
        let mut bare = position("DL1ONE");
        bare[13] &= !0x20;
        (&one).write_all(&kiss::encode(0, 0, &bare)).unwrap();
        wait(&t.net, || frames(&t.there).contains(&(1, false, position("DL1ONE"))));
    }

    #[test]
    fn a_program_over_agwpe() {
        let t = two();
        let port = free_port();
        let agwpe = server(port);
        t.here.with_core(|c| c.set_programs(config::Programs { agwpe, ..Default::default() }));
        let one = connect(&t, port);
        (&one).write_all(&agwpe::encode(0, agwpe::PORTS, &[])).unwrap();
        let head = read_from(&t.net, &one, agwpe::HEADER_LEN);
        let list = read_from(&t.net, &one, usize::from(head[28]));
        let list = agwpe::RadioPorts::parse(&list);
        assert_eq!(list.name(2), Some("Port2 with Loopback A2"));
        (&one).write_all(&agwpe::encode(0, agwpe::RAW_ON, &[])).unwrap();
        (&one).write_all(&agwpe::encode_frame(1, &position("DL1ONE"))).unwrap();
        wait(&t.net, || frames(&t.there).contains(&(2, false, position("DL1ONE"))));
        send(&t.there, 1, &position("DL1ABC"));
        let frame = position("DL1ABC");
        let got = read_from(&t.net, &one, agwpe::HEADER_LEN + 1 + frame.len());
        assert_eq!((got[0], got[4], &got[agwpe::HEADER_LEN + 1..]), (0, b'K', &frame[..]));
        // bytes that are no message: put out
        (&one).write_all(&[0xFF; 100]).unwrap();
        wait(&t.net, || states(&t.here).1.programs.is_empty());
    }

    /// Only the addresses named are let in from the network, this computer always.
    #[test]
    fn who_may_connect() {
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        let mut s = ProgramServer { network: true, ..server(8001) };
        assert!(s.allows(ip("192.168.1.7")) && s.allows(ip("127.0.0.1")));
        s.allowed = vec!["192.168.1.0/24".into(), " 10.0.0.5 ".into()];
        assert_eq!(s.bad_address(), None);
        assert!(s.allows(ip("192.168.1.7")) && s.allows(ip("10.0.0.5")));
        assert!(!s.allows(ip("192.168.2.7")) && !s.allows(ip("10.0.0.6")));
        s.allowed = vec!["kitchen".into()];
        assert_eq!(s.bad_address(), Some("kitchen"));
        assert!(!s.allows(ip("192.168.1.7")) && s.allows(ip("127.0.0.1")));
        s.allowed = vec!["0.0.0.0/0".into()];
        assert!(s.allows(ip("192.168.1.7")));
        s.network = false;
        assert!(!s.allows(ip("192.168.1.7")));
    }

    #[test]
    fn frames_of_a_device() {
        let m = MonitorFrame {
            src: "DL1ABC-7".into(),
            dest: "APRS".into(),
            digis: "DB0ABC DB0XYZ* WIDE2-1".into(),
            pid: 0xF0,
            text: b"hi".to_vec(),
            command: true,
            ..MonitorFrame::default()
        };
        let f = device_frame(&m).unwrap();
        assert_eq!(f.via.iter().map(|d| d.repeated).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(Frame::decode(&f.encode()).unwrap(), f);
        let rr = MonitorFrame { kind: FrameType::Rr, rx_seq: 5, ..m.clone() };
        let f = device_frame(&rr).unwrap();
        assert_eq!((f.kind(), f.info.len()), (FrameKind::RR, 0));
        assert!(device_frame(&MonitorFrame { kind: FrameType::Frmr, ..m.clone() }).is_none());
        assert!(device_frame(&MonitorFrame { dest: "?".into(), ..m }).is_none());
    }

    /// A port in use is told and tried again; one a device of Paxon connects to is left alone.
    #[test]
    fn a_port_that_is_taken() {
        let t = two();
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = u32::from(taken.local_addr().unwrap().port());
        let set = |c: &mut Core| {
            c.set_programs(config::Programs { kiss: server(port), ..Default::default() })
        };
        t.here.with_core(set);
        let k = states(&t.here).0;
        assert!(!k.listening && !k.error.is_empty() && !k.device_port, "{k:?}");
        drop(taken);
        t.net.advance(SECOND * 6);
        let k = states(&t.here).0;
        assert!(k.listening && k.error.is_empty(), "{k:?}");
        // Direwolf is to be there
        let settings =
            config::DirewolfSettings { host: "localhost".into(), port, ..Default::default() };
        let device = DeviceKind::Direwolf(settings);
        t.here.send(Command::AddPort { port: PortId(9), device, saved: vec![] });
        let k = states(&t.here).0;
        assert!(!k.listening && k.device_port, "{k:?}");
        t.here.send(Command::RemovePort { port: PortId(9) });
        t.net.settle();
        assert!(states(&t.here).0.listening);
    }
}
