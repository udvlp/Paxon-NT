//! File transfers as protocols of the core: a transfer of the `transfer` crate (Didadit,
//! AutoBin, 7Plus, GoText) runs on the data stream of a connection. Received files go to the
//! reception folder;
//! a file to send is one entry of the connection's send queue (the core starts them one after
//! the other).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use paxcore::{ConnectionInfo, Flow, OutputKind, Protocol, ProtocolIo, TransferProgress};
use services::sounds::SoundEvent;
use transfer::{Action, Detected, Kind, Output, SendJob, Transfer};

use crate::ext::Shared;
use crate::remote::is_terminal;

/// How often a transfer is polled while it waits to send.
const SEND_POLL: Duration = Duration::from_millis(50);
/// Once a second otherwise (the effective baud rate, timeouts).
const IDLE_POLL: Duration = Duration::from_secs(1);
/// Frames waiting or unacknowledged below which a sending transfer gets more to send.
const SEND_WINDOW: usize = 7;

type Started = std::io::Result<(Box<dyn Transfer>, Output)>;

enum State {
    /// A transfer the other station starts: its header line comes with the first data.
    Header(Kind),
    /// A file to send that has not got the data stream yet.
    Queued(SendJob),
    /// A file to send is opened and its MD5 computed in a thread (Init of the send module; a
    /// large file takes a while). Received data waits for it.
    Starting(Receiver<Started>),
    Running(Box<dyn Transfer>),
    Idle,
}

pub struct TransferProtocol {
    shared: Arc<Shared>,
    ctx: transfer::Context,
    state: State,
    /// The name shown with the progress.
    file_name: String,
    /// The name in the send queue; None for a file received.
    send_name: Option<String>,
    /// The last progress reported (with the effective baud rate).
    progress: TransferProgress,
    last_poll: Instant,
    /// Received while the file to send was prepared: the send module reads it once it runs.
    pending: Vec<u8>,
    /// Cancelled while the file was prepared: it ends as cancelled once it runs.
    cancel_pending: bool,
    /// Set when the connection ends: the preparation stops.
    stop: Arc<AtomicBool>,
}

/// The connection as the transfers see it.
fn context(shared: &Shared, info: &ConnectionInfo) -> transfer::Context {
    let s = shared.settings();
    transfer::Context {
        call: info.call.clone(),
        remote_terminal: is_terminal(info.station_type),
        incomplete_dir: s.folders.incomplete.clone(),
        reception_dir: s.folders.reception.clone(),
        // set from the link once the transfer runs (Status.Frack)
        frack: 0,
    }
}

impl TransferProtocol {
    fn new(shared: Arc<Shared>, ctx: transfer::Context, state: State) -> TransferProtocol {
        TransferProtocol {
            shared,
            ctx,
            state,
            file_name: String::new(),
            send_name: None,
            progress: TransferProgress::default(),
            last_poll: Instant::now(),
            pending: Vec::new(),
            cancel_pending: false,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// A transfer the other station has started with a header line of `kind`.
    pub fn receive(shared: Arc<Shared>, kind: Kind, info: &ConnectionInfo) -> TransferProtocol {
        let ctx = context(&shared, info);
        let _ = std::fs::create_dir_all(&ctx.incomplete_dir);
        TransferProtocol::new(shared, ctx, State::Header(kind))
    }

    /// A file to send (one entry of the connection's send queue).
    pub fn send(shared: Arc<Shared>, job: SendJob, info: &ConnectionInfo) -> TransferProtocol {
        let ctx = context(&shared, info);
        let name = transfer::ansi(&job.target_name());
        let mut p = TransferProtocol::new(shared, ctx, State::Queued(job));
        p.file_name = name.clone();
        p.send_name = Some(name);
        p
    }

    /// The file has the data stream: it is opened and its checksum computed in a thread;
    /// the status bar shows "Warte..." meanwhile (fts_preparing).
    fn prepare(&mut self, job: SendJob, io: &mut ProtocolIo) {
        self.ctx.frack = io.frack();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let _ = tx.send(transfer::start_send_until(job, ctx, &stop));
        });
        self.state = State::Starting(rx);
        self.progress = TransferProgress {
            file_name: self.file_name.clone(),
            preparing: true,
            ..TransferProgress::default()
        };
        io.progress(Some(self.progress.clone()));
    }

    /// The file of [`State::Starting`] is ready: the transfer runs with what was received
    /// meanwhile, or ends as cancelled if the user asked for it.
    fn started(&mut self, io: &mut ProtocolIo) -> Flow {
        let State::Starting(rx) = &self.state else {
            return Flow::Continue;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return Flow::Continue,
            Err(TryRecvError::Disconnected) => Err(std::io::Error::other("start failed")),
        };
        match r {
            Ok((mut t, out)) => {
                t.set_frack(io.frack());
                self.progress.preparing = false;
                self.state = State::Running(t);
                if self.apply(out, io) == Flow::Done {
                    return self.after_end(io);
                }
                if std::mem::take(&mut self.cancel_pending) {
                    // the end of the module comes first (e_finish before e_receivedata); what
                    // was received is text again
                    let flow = self.cancel(io);
                    return if flow == Flow::Done { self.after_end(io) } else { flow };
                }
                let data = std::mem::take(&mut self.pending);
                if data.is_empty() {
                    return Flow::Continue;
                }
                let State::Running(t) = &mut self.state else { return Flow::Continue };
                let out = t.receive(&data, Instant::now());
                self.apply(out, io)
            }
            Err(e) => {
                // the file cannot be sent: as an aborted transfer, with its sound
                io.prompt(&format!("{}: {e}", self.file_name));
                self.shared.play(SoundEvent::TransferError, Some(&self.ctx.call));
                self.state = State::Idle;
                self.after_end(io)
            }
        }
    }

    /// The transfer has ended: what was received for it and not read is text again.
    fn after_end(&mut self, io: &mut ProtocolIo) -> Flow {
        let data = std::mem::take(&mut self.pending);
        if !data.is_empty() {
            io.pass_back(&data);
        }
        Flow::Done
    }

    /// Carries out what the transfer asked for; Done once it has ended.
    fn apply(&mut self, out: Output, io: &mut ProtocolIo) -> Flow {
        let call = self.ctx.call.clone();
        let mut shows_progress = true;
        // the name of a file received, for the status bar, as soon as it is known
        if let State::Running(t) = &self.state {
            shows_progress = t.shows_progress();
            let name = t.file_name();
            if !name.is_empty() {
                self.file_name = transfer::ansi(&name);
            }
        }
        for a in out.actions {
            match a {
                Action::Send(p) => io.send(&p),
                // the echo only with local echo on
                Action::SendText { text, echo } => {
                    io.send(&text);
                    if echo {
                        io.echo(&paxcore::text::decode_for_console(&text, false));
                    }
                }
                // shown always
                Action::ShowSent(b) => {
                    io.display(&paxcore::text::decode_for_console(&b, false), OutputKind::Sent)
                }
                Action::ShowReceived(b) => {
                    io.display(&paxcore::text::decode_for_console(&b, false), OutputKind::Received)
                }
                Action::Prompt(s) => io.prompt(&s),
                // a receive-only transfer (GoText) shows no progress in the status bar
                Action::Progress { .. } | Action::Baudrate(_) if !shows_progress => {}
                Action::Progress { done, total } => {
                    self.progress = TransferProgress {
                        file_name: self.file_name.clone(),
                        percent: if total > 0 {
                            (done as f64 * 100.0 / total as f64) as f32
                        } else {
                            0.0
                        },
                        bytes: done,
                        total,
                        baud: self.progress.baud,
                        preparing: false,
                    };
                    io.progress(Some(self.progress.clone()));
                }
                // the status bar's effective baud rate goes with the progress
                Action::Baudrate(b) => {
                    if self.progress.baud != b {
                        self.progress.baud = b;
                        self.progress.file_name = self.file_name.clone();
                        io.progress(Some(self.progress.clone()));
                    }
                }
                Action::Sound(s) => {
                    let event = match s {
                        transfer::Sound::Start => SoundEvent::TransferStart,
                        transfer::Sound::Success => SoundEvent::TransferSuccess,
                        transfer::Sound::Cancel => SoundEvent::TransferCancel,
                        transfer::Sound::Error => SoundEvent::TransferError,
                    };
                    self.shared.play(event, Some(&call));
                }
                Action::Saved(p) => {
                    if let Some(n) = p.file_name() {
                        self.file_name = n.to_string_lossy().into_owned();
                    }
                }
            }
        }
        let Some(end) = out.end else {
            return Flow::Continue;
        };
        self.state = State::Idle;
        self.progress = TransferProgress::default();
        io.progress(None);
        // what came after the end belongs to the text stream
        if !end.leftover.is_empty() {
            io.pass_back(&end.leftover);
        }
        Flow::Done
    }

    fn wake(&self, io: &mut ProtocolIo) {
        let d = match &self.state {
            State::Running(t) if t.wants_send_ready() => SEND_POLL,
            State::Starting(_) | State::Queued(_) => SEND_POLL,
            _ => IDLE_POLL,
        };
        io.wake_in(d);
    }
}

impl Protocol for TransferProtocol {
    fn name(&self) -> &str {
        "transfer"
    }

    fn send_name(&self) -> Option<String> {
        self.send_name.clone()
    }

    fn receive(&mut self, data: &[u8], io: &mut ProtocolIo) -> Flow {
        let now = Instant::now();
        let flow = match std::mem::replace(&mut self.state, State::Idle) {
            State::Header(kind) => {
                // the header line first, then what came with it
                let n = data.iter().position(|&b| b == b'\r').map_or(data.len(), |i| i + 1);
                let d = Detected { kind, header: data[..n].to_vec(), rest: data[n..].to_vec() };
                let (mut t, out) = transfer::start_receive(d, self.ctx.clone(), now);
                t.set_frack(io.frack());
                self.state = State::Running(t);
                self.apply(out, io)
            }
            State::Running(mut t) => {
                let out = t.receive(data, now);
                self.state = State::Running(t);
                self.apply(out, io)
            }
            s @ (State::Starting(_) | State::Queued(_)) => {
                // the send module reads it once it runs
                self.state = s;
                self.pending.extend_from_slice(data);
                Flow::Continue
            }
            State::Idle => {
                io.pass_back(data);
                Flow::Done
            }
        };
        if flow == Flow::Continue {
            self.wake(io);
        }
        flow
    }

    fn poll(&mut self, io: &mut ProtocolIo) -> Flow {
        let now = Instant::now();
        match std::mem::replace(&mut self.state, State::Idle) {
            State::Queued(job) => self.prepare(job, io),
            State::Idle => return self.after_end(io),
            s => self.state = s,
        }
        if matches!(self.state, State::Starting(_)) && self.started(io) == Flow::Done {
            return Flow::Done;
        }
        let mut flow = Flow::Continue;
        // more to send while the link has room
        for _ in 0..SEND_WINDOW {
            let State::Running(t) = &mut self.state else {
                break;
            };
            if !t.wants_send_ready() || io.queued() >= SEND_WINDOW {
                break;
            }
            let out = t.send_ready(now);
            flow = self.apply(out, io);
            if flow == Flow::Done {
                return flow;
            }
        }
        if now.duration_since(self.last_poll) >= IDLE_POLL
            && let State::Running(t) = &mut self.state
        {
            self.last_poll = now;
            t.set_frack(io.frack());
            let out = t.poll(now);
            flow = self.apply(out, io);
        }
        if flow == Flow::Continue {
            self.wake(io);
        }
        flow
    }

    fn user_text(&mut self, data: &[u8], io: &mut ProtocolIo) -> bool {
        let State::Running(t) = &mut self.state else {
            return false;
        };
        match t.user_text(data) {
            Some(out) => {
                // the end of a transfer here does not end the protocol before the core asks
                let _ = self.apply(out, io);
                true
            }
            None => false,
        }
    }

    /// Ends the file being transferred as cancelled; the files
    /// still queued follow. A file being prepared ends so once it is ready.
    fn cancel(&mut self, io: &mut ProtocolIo) -> Flow {
        match &mut self.state {
            State::Running(t) => {
                let out = t.cancel();
                let done = out.end.is_some() || t.is_done();
                let flow = self.apply(out, io);
                if done { Flow::Done } else { flow }
            }
            State::Starting(_) | State::Queued(_) => {
                self.cancel_pending = true;
                Flow::Continue
            }
            State::Header(_) | State::Idle => Flow::Done,
        }
    }

    fn disconnected(&mut self) {
        // the checksum thread stops; a part file goes with its job
        self.stop.store(true, Ordering::Relaxed);
        if let State::Running(t) = &mut self.state {
            let _ = t.disconnected();
        }
        self.state = State::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::{ExtSettings, Folders};
    use services::sounds::Sounds;
    use std::collections::VecDeque;

    /// Counts the tones played.
    struct Count(Arc<std::sync::atomic::AtomicUsize>);

    impl services::sounds::AudioBackend for Count {
        fn play_wav(&mut self, _path: &std::path::Path) {}
        fn play_samples(&mut self, _samples: &[f32], _rate: u32) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Program parts with the tone of `event` counted in `played`.
    fn shared(
        dir: &std::path::Path,
        event: &str,
        played: &Arc<std::sync::atomic::AtomicUsize>,
    ) -> Arc<Shared> {
        let mut c = config::Config::default();
        let tone = config::Sound { signal: config::Signal::PcSpeaker, ..Default::default() };
        c.sounds.insert(event.into(), tone);
        Arc::new(Shared::new(
            stationdb::StationDatabase::from_entries([]),
            ExtSettings::new(&c, Folders::new(&c.files, Some(dir))),
            Sounds::with_backend(Box::new(Count(played.clone()))),
        ))
    }

    fn wait_for(played: &Arc<std::sync::atomic::AtomicUsize>) -> bool {
        for _ in 0..200 {
            if played.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// A file that cannot be opened when its turn comes: a message and the error sound.
    #[test]
    fn a_file_that_cannot_start_sounds_the_error() {
        let dir = tempfile::tempdir().unwrap();
        let played = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let shared = shared(dir.path(), "transfer_error", &played);
        let job = SendJob::new(dir.path().join("weg.txt"), transfer::Protocol::Didadit);
        let info = ConnectionInfo { channel: 1, call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        let mut done = false;
        for _ in 0..200 {
            let mut io = ProtocolIo::detached(&info, &mut q);
            if p.poll(&mut io) == Flow::Done {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(done);
        assert!(wait_for(&played), "no error sound");
    }

    /// Stop while the file is prepared: once it is ready it ends as cancelled (ABORT block,
    /// cancel sound) instead of being dropped without a word.
    #[test]
    fn stop_while_preparing_cancels_once_ready() {
        let dir = tempfile::tempdir().unwrap();
        let played = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let shared = shared(dir.path(), "transfer_cancel", &played);
        let path = dir.path().join("a.txt");
        std::fs::write(&path, vec![b'x'; 4000]).unwrap();
        let job = SendJob::new(&path, transfer::Protocol::Didadit);
        let info = ConnectionInfo { channel: 1, call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        assert_eq!(p.send_name().as_deref(), Some("a.txt"));
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.cancel(&mut io), Flow::Continue);
        let mut done = false;
        for _ in 0..200 {
            let mut io = ProtocolIo::detached(&info, &mut q);
            if p.poll(&mut io) == Flow::Done {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(done);
        // the header, INFO, then the ABORT block
        assert_eq!(q.front().map(Vec::as_slice), Some(&b"#DIDADIT#\r"[..]));
        let abort = q.iter().any(|p| {
            p.len() > 2
                && p[0] == 0xC0
                && transfer::didadit_decode_block(&p[1..p.len() - 1])
                    .is_some_and(|b| b.id == transfer::didadit_proto::BLOCK_ABORT)
        });
        assert!(abort, "{q:?}");
        assert!(wait_for(&played), "no cancel sound");
    }

    /// What arrives while the file is prepared goes to the send module once it runs.
    #[test]
    fn data_received_while_preparing_waits_for_the_send() {
        let dir = tempfile::tempdir().unwrap();
        let played = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let shared = shared(dir.path(), "transfer_error", &played);
        let path = dir.path().join("b.txt");
        std::fs::write(&path, vec![b'y'; 2000]).unwrap();
        let job = SendJob::new(&path, transfer::Protocol::AutoBin);
        let info = ConnectionInfo { channel: 1, call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        // the receiver refuses before the header is out: the refusal belongs to the send
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b"#NO#\r", &mut io), Flow::Continue);
        let mut done = false;
        for _ in 0..200 {
            let mut io = ProtocolIo::detached(&info, &mut q);
            if p.poll(&mut io) == Flow::Done {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(done, "#NO# did not end the send");
        assert!(wait_for(&played), "no error sound");
    }

    /// A part file is deleted when the connection ends while its checksum is computed.
    #[test]
    fn disconnect_while_preparing_deletes_the_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let played = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let shared = shared(dir.path(), "transfer_error", &played);
        let src = dir.path().join("gross.bin");
        std::fs::write(&src, vec![7u8; 12 * 1024]).unwrap();
        let mut pre = transfer::Preprocessor::new(&src, transfer::Protocol::Didadit);
        pre.size_per_part = 5;
        pre.temp_dir = dir.path().join("tmp");
        let jobs = pre.prepare().unwrap();
        let info = ConnectionInfo { channel: 1, call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut ps: Vec<TransferProtocol> =
            jobs.into_iter().map(|j| TransferProtocol::send(shared.clone(), j, &info)).collect();
        let mut io = ProtocolIo::detached(&info, &mut q);
        let _ = ps[0].poll(&mut io);
        for p in &mut ps {
            p.disconnected();
        }
        drop(ps);
        let count = || std::fs::read_dir(dir.path().join("tmp")).unwrap().count();
        for _ in 0..200 {
            if count() == 0 {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("part files left: {}", count());
    }

    /// GoText reports no progress for the status bar.
    #[test]
    fn gotext_shows_no_progress() {
        let dir = tempfile::tempdir().unwrap();
        let played = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let shared = shared(dir.path(), "transfer_error", &played);
        let info = ConnectionInfo { channel: 1, call: "DL1ABC".into(), ..Default::default() };
        let mut p = TransferProtocol::receive(shared, Kind::GoText, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b" go_text. info.txt\rZeile\r", &mut io), Flow::Continue);
        assert!(!matches!(p.state, State::Running(ref t) if t.shows_progress()));
        assert_eq!(p.progress, TransferProgress::default());
    }
}
