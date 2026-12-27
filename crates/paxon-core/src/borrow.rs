//! The port of another Paxon ([`BorrowedPort`], the device `paxon` of the settings): the radio is
//! on that computer, which lends the port ([`paxcore::Command::BorrowPort`]); AX.25 runs here.
//!
//! The device has a thread of its own with a connection to the other core as one of its clients.
//! While it is broken the port stays for a minute as if nobody was heard, so that the links over
//! it go on after a short break; then it is lost until the port is borrowed again.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use config::PaxonSettings;
use i18n::{device as D, tr};
use paxcore::{
    Command, CoreLink, DeviceStatus, Event, LentPort, LoanCommand, LoanEnd, LoanEvent, LoanRefusal,
    Port, PortError, PortInfo, PortSink, RawFrame, RequestId, TestSignal, Waker,
};
use paxon_base::log;
use paxon_engine::specs::borrowed_access;
use paxon_link::access::Access;
use paxon_link::link::{ConnectError, CoreChoice, RemoteLink};

/// How long the port goes on without a connection to the other core before it is lost.
const BREAK: Duration = Duration::from_secs(60);
/// How long an answer of the other core is waited for.
const ANSWER: Duration = Duration::from_secs(10);
/// How often the other core is asked whether it lends the port (again).
const ASK: Duration = Duration::from_secs(5);
/// The pauses between the tries to connect.
const AGAIN: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
];
const REQUEST: RequestId = RequestId(1);

/// What the device's thread is to do.
enum Do {
    /// The connection has something.
    Look,
    Frames(Vec<Vec<u8>>),
    Dama(bool),
    Calibrate(u32),
    TestSignal(TestSignal, u32),
    End,
}

/// The port of another Paxon as a port of this core.
pub struct BorrowedPort {
    settings: PaxonSettings,
    info: PortInfo,
    device: Option<Sender<Do>>,
}

impl BorrowedPort {
    /// `info`: what the port tells about itself ([`paxon_engine::specs::DeviceSpec::info`]).
    pub fn new(settings: PaxonSettings, info: PortInfo) -> BorrowedPort {
        BorrowedPort { settings, info, device: None }
    }

    fn put(&self, what: Do) {
        if let Some(d) = &self.device {
            let _ = d.send(what);
        }
    }
}

impl Port for BorrowedPort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        self.close();
        let choice = there(borrowed_access(&self.settings)).map_err(PortError::Device)?;
        if self.settings.port.is_empty() {
            return Err(PortError::Device(tr!(D::PAXON_NO_PORT).to_string()));
        }
        // (the port is there once it is borrowed)
        let connecting = tr!(D::PAXON_CONNECTING).to_string();
        sink.lost(&connecting);
        let (tx, rx) = mpsc::channel();
        let borrower = Borrower {
            port: self.settings.port.clone(),
            ready_text: self.info.ready_text.clone(),
            choice,
            sink,
            wake: waker(tx.clone()),
            dama: false,
            shown: Some(connecting),
            broken: None,
        };
        thread::Builder::new()
            .name("borrowed port".into())
            .spawn(move || borrower.run(&rx))
            .map_err(|e| PortError::Device(e.to_string()))?;
        self.device = Some(tx);
        Ok(self.info.clone())
    }

    fn send(&mut self, frame: &[u8]) {
        self.put(Do::Frames(vec![frame.to_vec()]));
    }

    fn send_all(&mut self, frames: Vec<Vec<u8>>) {
        self.put(Do::Frames(frames));
    }

    fn calibrate(&mut self, minutes: u32) {
        self.put(Do::Calibrate(minutes));
    }

    fn test_signal(&mut self, signal: TestSignal, seconds: u32) {
        self.put(Do::TestSignal(signal, seconds));
    }

    fn set_dama(&mut self, on: bool) {
        self.put(Do::Dama(on));
    }

    /// The thread ends by itself (it may be connecting); what it reports then nobody takes.
    fn close(&mut self) {
        self.put(Do::End);
        self.device = None;
    }
}

impl Drop for BorrowedPort {
    fn drop(&mut self) {
        self.close();
    }
}

/// The core that `access` leads to; Err: why there is none.
fn there(access: Option<Access>) -> Result<CoreChoice, String> {
    let access = access.ok_or_else(|| tr!(D::PAXON_NO_ACCESS).to_string())?;
    if access.relay.is_none() && access.address.is_none() {
        return Err(tr!(D::PAXON_NO_ADDRESS).to_string());
    }
    Ok(CoreChoice::from_access(&access))
}

/// Tells the thread at the other end of `tx` to look at its connection.
fn waker(tx: Sender<Do>) -> Waker {
    let tx = Mutex::new(tx);
    Arc::new(move || {
        let _ = tx.lock().unwrap_or_else(PoisonError::into_inner).send(Do::Look);
    })
}

/// Why the other core is not connected, for the user.
fn why(e: &ConnectError) -> String {
    use i18n::form::core_connection as t;
    match e {
        ConnectError::UnknownKey { .. } => tr!(t::UNKNOWN_KEY).to_string(),
        ConnectError::Version { newer, program, protocol, .. } => {
            let version = match program.as_str() {
                "" => protocol.to_string(),
                program => program.to_string(),
            };
            if *newer { tr!(t::NEWER, version) } else { tr!(t::OLDER, version) }
        }
        e => e.to_string(),
    }
}

/// Connects to the core `choice` names, which must lend ports.
fn connect(choice: &CoreChoice, wake: Waker) -> Result<RemoteLink, String> {
    let link = choice.connect_borrower(wake).map_err(|e| why(&e))?;
    match link.lends_ports() {
        true => Ok(link),
        false => Err(tr!(D::PAXON_TOO_OLD).to_string()),
    }
}

/// Why the port is not borrowed.
fn refusal(r: &LoanRefusal) -> String {
    match r {
        LoanRefusal::UnknownPort => tr!(D::PAXON_UNKNOWN_PORT).to_string(),
        LoanRefusal::NotLent => tr!(D::PAXON_NOT_LENT).to_string(),
        LoanRefusal::InUse { by } => tr!(D::PAXON_IN_USE, by.as_str()),
    }
}

/// The ports that the Paxon of the access line `access` lends; Err: why it does not tell.
pub(crate) fn lent_ports(access: &str) -> Result<Vec<LentPort>, String> {
    let (tx, rx) = mpsc::channel();
    let link = connect(&there(Access::parse(access).ok())?, waker(tx))?;
    link.send(Command::LentPorts { request: REQUEST });
    let until = Instant::now() + ANSWER;
    loop {
        for e in link.take_events() {
            if let Event::LentPorts { ports, .. } = e {
                return Ok(ports);
            }
        }
        let left = until.saturating_duration_since(Instant::now());
        if link.closed() || left.is_zero() {
            return Err(tr!(D::PAXON_LOST).to_string());
        }
        let _ = rx.recv_timeout(left);
    }
}

/// Gives the port of the device `p`, which has been deleted, back to the other Paxon, if that can
/// be reached now; its owner can always take it back there.
pub(crate) fn give_back(p: &PaxonSettings) {
    let link = there(borrowed_access(p)).and_then(|choice| connect(&choice, Arc::new(|| {})));
    match link {
        Ok(link) => {
            link.send(Command::ReturnPort { port: p.port.clone() });
            Box::new(link).shutdown(false);
            log::info(format_args!("port {} given back to the other Paxon", p.port));
        }
        Err(e) => log::error(format_args!("port {} not given back: {e}", p.port)),
    }
}

/// The thread of the device.
struct Borrower {
    port: String,
    ready_text: String,
    choice: CoreChoice,
    sink: PortSink,
    wake: Waker,
    /// A DAMA master controls the channel.
    dama: bool,
    /// Why the port is lost, as the core was told it; None: it works.
    shown: Option<String>,
    /// Since when the connection of a working port is broken.
    broken: Option<Instant>,
}

/// The device is to end.
struct End;

impl Borrower {
    fn run(mut self, rx: &Receiver<Do>) {
        let mut tries = 0;
        loop {
            let connected = connect(&self.choice, self.wake.clone());
            // (what was to go meanwhile is too late)
            if self.skip(rx).is_err() {
                return;
            }
            let why = match connected {
                Ok(link) => {
                    tries = 0;
                    if self.with(link, rx).is_err() {
                        return;
                    }
                    // the frames that waited there for the channel are gone
                    self.sink.waiting(false);
                    if self.shown.is_none() {
                        self.broken = Some(Instant::now());
                    }
                    tr!(D::PAXON_LOST).to_string()
                }
                Err(e) => e,
            };
            let pause = Instant::now() + AGAIN[tries.min(AGAIN.len() - 1)];
            tries += 1;
            loop {
                let over = self.broken.map(|b| b + BREAK);
                if over.is_none_or(|t| Instant::now() >= t) {
                    self.lost(&why);
                }
                let next = over.filter(|_| self.shown.is_none()).map_or(pause, |t| t.min(pause));
                let left = next.saturating_duration_since(Instant::now());
                match rx.recv_timeout(left) {
                    Ok(Do::End) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(what) => self.note(&what),
                    Err(RecvTimeoutError::Timeout) if Instant::now() >= pause => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        }
    }

    /// Passes over what waits.
    fn skip(&mut self, rx: &Receiver<Do>) -> Result<(), End> {
        for what in rx.try_iter() {
            if matches!(what, Do::End) {
                return Err(End);
            }
            self.note(&what);
        }
        Ok(())
    }

    /// Keeps what counts for the next loan too.
    fn note(&mut self, what: &Do) {
        if let Do::Dama(on) = what {
            self.dama = *on;
        }
    }

    /// The port does not work, `why`.
    fn lost(&mut self, why: &str) {
        self.broken = None;
        if self.shown.as_deref() != Some(why) {
            self.sink.lost(why);
            self.shown = Some(why.to_string());
        }
    }

    fn ready(&mut self) {
        self.broken = None;
        if self.shown.take().is_some() {
            self.sink.status(DeviceStatus::Ready, &self.ready_text);
        }
    }

    /// Borrows the port over `link` and serves it until the connection breaks.
    fn with(&mut self, link: RemoteLink, rx: &Receiver<Do>) -> Result<(), End> {
        let mut loan = None;
        let port = self.port.clone();
        let borrow = || {
            let (port, by) = (port.clone(), String::new());
            link.send(Command::BorrowPort { request: REQUEST, port, by });
        };
        borrow();
        let mut ask = Instant::now() + ASK;
        loop {
            for e in link.take_events() {
                match e {
                    Event::PortBorrowed { loan: Some(id), calibration, .. } => {
                        loan = Some(id);
                        self.sink.calibration(calibration);
                        if self.dama {
                            link.send(Command::Loan {
                                loan: id,
                                what: LoanCommand::Dama { on: true },
                            });
                        }
                    }
                    Event::PortBorrowed { refused, .. } => {
                        let why = refused.as_ref().map(refusal).unwrap_or_default();
                        self.lost(&why);
                    }
                    Event::Loan { loan: id, what } if Some(id) == loan => {
                        if let LoanEvent::Ended { why } = what {
                            loan = None;
                            self.sink.waiting(false);
                            self.lost(match why {
                                LoanEnd::Returned => tr!(D::PAXON_RETURNED),
                                LoanEnd::Gone => tr!(D::PAXON_UNKNOWN_PORT),
                                LoanEnd::Replaced => tr!(D::PAXON_LOST),
                            });
                        } else {
                            self.take(what);
                        }
                    }
                    // (lent again; one with the same key that has it keeps it)
                    Event::LentPorts { ports, .. } if loan.is_none() => {
                        let ids: Vec<String> = ports.iter().map(|p| p.id.clone()).collect();
                        let at = PortInfo::named(&ids, &port);
                        if at.is_some_and(|i| ports[i].by.is_empty()) {
                            borrow();
                        }
                    }
                    _ => {}
                }
            }
            if link.closed() {
                return Ok(());
            }
            if Instant::now() >= ask {
                ask = Instant::now() + ASK;
                if loan.is_none() {
                    link.send(Command::LentPorts { request: REQUEST });
                }
            }
            let what = match rx.recv_timeout(ask.saturating_duration_since(Instant::now())) {
                Ok(what) => what,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => Do::End,
            };
            self.note(&what);
            let what = match what {
                Do::Look => continue,
                Do::Frames(frames) => {
                    let frames = frames.into_iter().map(|data| RawFrame { data }).collect();
                    LoanCommand::Frames { frames }
                }
                Do::Dama(on) => LoanCommand::Dama { on },
                Do::Calibrate(minutes) => LoanCommand::Calibrate { minutes },
                Do::TestSignal(signal, seconds) => LoanCommand::TestSignal { signal, seconds },
                Do::End => LoanCommand::End,
            };
            let end = matches!(what, LoanCommand::End);
            if let Some(loan) = loan {
                link.send(Command::Loan { loan, what });
            }
            if end {
                // (the last frames, a DISC among them, are written before the connection closes)
                Box::new(link).shutdown(false);
                return Err(End);
            }
        }
    }

    /// What comes from the port.
    fn take(&mut self, what: LoanEvent) {
        match what {
            LoanEvent::Frame { frame } => {
                self.sink.frame(frame.data);
            }
            LoanEvent::Waiting { on } => {
                self.sink.waiting(on);
            }
            LoanEvent::Signal { stats } => {
                self.sink.signal(stats);
            }
            LoanEvent::Heard { frame } => {
                self.sink.heard(frame);
            }
            LoanEvent::Lost { text } => self.lost(&tr!(D::PAXON_THERE, text)),
            LoanEvent::Ready => self.ready(),
            LoanEvent::Ended { .. } => {}
        }
    }
}
