//! The servers for other programs ([`config::Programs`]): KISS over TCP and the interface of
//! the AGW Packet Engine. A program (APRS) receives the frames of the frame ports and sends
//! its own, which go out like those of the core: in the monitor, in turn with the core's, with
//! the parameters of the device. The ports have numbers in the order of the devices, the first
//! one 0 in both protocols; with one radio channel chosen there is only that.
//!
//! Every server has a thread that waits for programs, every program one that reads and one that
//! writes; what they have to tell comes as [`Input::Program`]. The core never waits for a
//! program: one that does not take its frames is put out.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ax25::Frame;
use config::{DeviceKind, ProgramServer};
use devices::{agwpe, kiss};

use super::{Core, Input, Layer};
use crate::api::{Event, ProgramServerState};
use crate::ids::PortId;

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
    kiss: Server,
    agwpe: Server,
    /// The number of the last listener or program.
    last: u64,
}

struct Server {
    kind: Kind,
    settings: ProgramServer,
    listening: Option<Listening>,
    /// Why it does not listen.
    error: String,
    /// A device of Paxon itself connects to this port.
    device_port: bool,
    /// When it tries again.
    again: Option<Instant>,
    programs: Vec<Program>,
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
struct Program {
    number: u64,
    peer: SocketAddr,
    stream: Arc<TcpStream>,
    out: SyncSender<Vec<u8>>,
    /// Tells its reader that the core has taken the last bytes.
    taken: Sender<()>,
    side: Side,
    /// Its last frames not yet seen going out.
    own: VecDeque<(PortId, Frame)>,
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
    /// Whether `frame`, going out on `port`, is one it has sent itself; it is forgotten then.
    fn is_own(&mut self, port: PortId, frame: &Frame) -> bool {
        // (a DAMA master may have marked it)
        let same =
            |(p, f): &(PortId, Frame)| *p == port && *f == Frame { dama: f.dama, ..frame.clone() };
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

    fn state(&self, radios: Vec<String>) -> ProgramServerState {
        ProgramServerState {
            listen: self.address().map(|a| a.to_string()).unwrap_or_default(),
            listening: self.listening.is_some(),
            error: self.error.clone(),
            device_port: self.device_port,
            programs: self.programs.iter().map(|p| p.peer.to_string()).collect(),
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

fn write(mut stream: &TcpStream, out: &Receiver<Vec<u8>>) {
    while let Ok(data) = out.recv() {
        if stream.write_all(&data).is_err() {
            break;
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
    }

    /// The radio ports of a server with the radio channel `radio` (empty: all) in the order of
    /// their numbers, as places in the list of the ports.
    fn program_ports(&self, radio: &str) -> Vec<usize> {
        let mut all: Vec<usize> =
            (0..self.ports.len()).filter(|&i| self.is_program_port(i, radio)).collect();
        // (the settings may have the devices in another order than they were added)
        let place = |i: &usize| {
            let no = self.ports[*i].no;
            (self.device_numbers.get(&no).copied().unwrap_or(no.0), no)
        };
        all.sort_by_key(place);
        all
    }

    fn is_program_port(&self, i: usize, radio: &str) -> bool {
        let p = &self.ports[i];
        matches!(p.layer, Layer::Frame(_))
            && (radio.is_empty()
                || self
                    .port_info(i)
                    .is_some_and(|info| info.id == radio || info.node_id() == radio))
    }

    /// What the port tells about itself, or will once it is open.
    fn port_info(&self, i: usize) -> Option<crate::port::PortInfo> {
        let p = &self.ports[i];
        p.info.clone().or_else(|| self.devices.info(self.kinds.get(&p.no)?))
    }

    /// The names of the [`Self::program_ports`].
    fn program_radios(&self, radio: &str) -> Vec<String> {
        let name = |i| self.port_info(i).map(|info| info.name).unwrap_or_default();
        self.program_ports(radio).into_iter().map(name).collect()
    }

    /// How the servers stand: KISS and AGWPE.
    pub(super) fn program_states(&self) -> (ProgramServerState, ProgramServerState) {
        let state = |s: &Server| s.state(self.program_radios(&s.settings.radio));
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
    }

    /// A program has connected (dropped again, if it is one too many or its server has ended).
    fn program_there(&mut self, kind: Kind, listener: u64, stream: TcpStream, peer: SocketAddr) {
        let number = self.programs.number();
        let tx = self.input_tx.clone();
        let s = self.programs.server(kind);
        let current = s.listening.as_ref().is_some_and(|l| l.number == listener);
        if !current || s.programs.len() >= MAX_PROGRAMS {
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
        let program = Program { number, peer, stream, out, taken, side, own: VecDeque::new() };
        let (a, b) = (program.stream.clone(), program.stream.clone());
        let thread = |name: &str| std::thread::Builder::new().name(name.into());
        let running = thread("program-send").spawn(move || write(&a, &waiting)).is_ok()
            && thread("program-read").spawn(move || read(number, &b, &more, &tx)).is_ok();
        if running {
            s.programs.push(program);
        }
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
        let ports = self.program_ports(&radio);
        let names = match kind {
            Kind::Kiss => Vec::new(),
            Kind::Agwpe => self.program_radios(&radio),
        };
        let p = &mut self.programs.server(kind).programs[i];
        let mut frames = Vec::new();
        let well = match &mut p.side {
            Side::Kiss(d) => {
                d.input(data, |port, f| frames.push((port, f)));
                true
            }
            Side::Agwpe(s) => match s.input(data, &names) {
                Ok(t) => {
                    frames = t.frames;
                    t.answer.is_empty() || p.out.try_send(t.answer).is_ok()
                }
                Err(agwpe::OutOfStep) => false,
            },
        };
        let _ = p.taken.send(());
        for (port, raw) in frames {
            if let Some(&pi) = ports.get(usize::from(port)) {
                self.program_frame(kind, i, pi, raw);
            }
        }
        if !well {
            self.put_out(number);
        }
    }

    /// A frame of program `i` for the port `pi`: out with those of the core. On a port that does
    /// not run it is dropped, as a TNC without a radio does.
    fn program_frame(&mut self, kind: Kind, i: usize, pi: usize, mut raw: Vec<u8>) {
        if raw.len() < 15 || !self.ports[pi].running {
            return;
        }
        // the mark of a DAMA master (the bit clear), which not every program knows to set: the
        // stations would take the program for one
        raw[13] |= 0x20;
        let Some(frame) = Frame::decode(&raw) else { return };
        let no = self.ports[pi].no;
        let p = &mut self.programs.server(kind).programs[i];
        if p.own.len() == OWN_FRAMES {
            p.own.pop_front();
        }
        p.own.push_back((no, frame));
        if let Some(f) = self.ports[pi].frame() {
            f.engine.send_frame(raw);
        }
    }

    /// A frame of the port `port`, received or going out: to the programs that want it.
    pub(super) fn frame_to_programs(&mut self, port: PortId, frame: &Frame, sent: bool) {
        let wall = self.now.wall;
        let part = |n: i8| u8::try_from(n).unwrap_or_default();
        let time = (part(wall.hour()), part(wall.minute()), part(wall.second()));
        for kind in [Kind::Kiss, Kind::Agwpe] {
            let s = self.programs.server(kind);
            if s.programs.is_empty() {
                continue;
            }
            let (radio, with_sent) = (s.settings.radio.clone(), s.settings.sent);
            let place = self.program_ports(&radio).iter().position(|&i| self.ports[i].no == port);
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
                data.is_empty() || p.out.try_send(data).is_ok()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Command, RequestId, Settings};
    use crate::ext::NoExtensions;
    use crate::port::LoopbackPort;
    use crate::testing::{TestCore, TestNet};

    const SECOND: Duration = Duration::from_secs(1);

    /// A core with two ports, whose other ends are the ports of a second one.
    struct Two {
        net: TestNet,
        here: TestCore,
        there: TestCore,
    }

    fn two() -> Two {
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
    fn free_port() -> u32 {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        l.local_addr().unwrap().port().into()
    }

    fn server(port: u32) -> ProgramServer {
        ProgramServer { on: true, port, ..Default::default() }
    }

    fn states(c: &TestCore) -> (ProgramServerState, ProgramServerState) {
        c.send(Command::ProgramServers { request: RequestId(1) });
        let found = c.take_events().into_iter().find_map(|e| match e {
            Event::ProgramServers { kiss, agwpe, .. } => Some((kiss, agwpe)),
            _ => None,
        });
        found.expect("an answer")
    }

    /// Lets the net run until `done`: the programs are on real sockets, their bytes take a
    /// moment of real time.
    fn wait(net: &TestNet, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "nothing has come");
            net.settle();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn connect(t: &Two, port: u32) -> TcpStream {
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
    fn read_from(net: &TestNet, mut s: &TcpStream, n: usize) -> Vec<u8> {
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

    fn position(from: &str) -> Vec<u8> {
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
    fn frames(c: &TestCore) -> Vec<(u32, bool, Vec<u8>)> {
        c.send(Command::Frames { request: RequestId(2), after: Some(0) });
        let found = c.take_events().into_iter().find_map(|e| match e {
            Event::Frames { frames, .. } => Some(frames),
            _ => None,
        });
        found.unwrap().into_iter().map(|f| (f.port.0, f.sent, f.data)).collect()
    }

    fn send(c: &TestCore, port: u32, frame: &[u8]) {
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
