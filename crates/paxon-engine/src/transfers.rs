//! File transfers as protocols of the core: a transfer of the `transfer` crate (Didadit,
//! AutoBin, YAPP, 7Plus, GoText) runs on the data stream of a connection. Received files go to the
//! reception folder;
//! a file to send is one entry of the connection's send queue (the core starts them one after
//! the other).

use portable::time::{Duration, Instant};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use i18n::{received_files as R, tr};
use paxcore::{
    ConnectionInfo, Flow, OutputKind, Protocol, ProtocolIo, StationType, TransferProgress,
};
use services::sounds::SoundEvent;
use transfer::{
    Action, Detected, Drain, Drained, Kind, LineKind, Notice, Output, PrepareError, SendJob,
    Transfer, Work, WorkDone,
};

use crate::state::{Shared, is_terminal};

/// How often a transfer is polled while it waits to send.
const SEND_POLL: Duration = Duration::from_millis(50);
/// Once a second otherwise (the effective baud rate, timeouts).
const IDLE_POLL: Duration = Duration::from_secs(1);
/// Frames waiting or unacknowledged below which a sending transfer gets more to send, at
/// least: more on a link with a longer window ([`ProtocolIo::window`]).
const SEND_WINDOW: usize = 7;
/// How long the end of a connection waits for the report on a 7Plus file.
const DECODE_WAIT: Duration = Duration::from_millis(500);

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
    /// The transfer has ended for the user; the rest of the file still arrives.
    Draining(Drain),
    /// The transfer has ended; its file is being decoded ([`TransferProtocol::decode`]), and
    /// what is received waits for the report.
    Decoding,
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
    /// The result of the work the transfer asked for (an MD5, storing a file), done in a
    /// thread: the transfer waits for it.
    work: Option<Receiver<WorkDone>>,
    /// The work is storing the received file ([`Work::Combine`]).
    storing: bool,
    /// The outcomes of decoding the received 7Plus files.
    decoding: Option<Receiver<Vec<transfer::SevenPlusOutcome>>>,
}

/// The text of a notice that is one sentence of its own, as it also goes to a remote terminal.
fn simple_text(n: &Notice) -> Option<&'static str> {
    use i18n::{
        autobin_receive as ar, autobin_send as as_, didadit_receive as dr, didadit_send as ds,
        gotext_receive as gr, seven_plus_receive as sr, yapp_receive as yr, yapp_send as ys,
    };
    let line = |k: &LineKind, seven, go| match k {
        LineKind::SevenPlus => seven,
        LineKind::GoText => go,
    };
    Some(match n {
        Notice::AutoBinSendOk => tr!(as_::AUTOBIN_SEND_OK),
        Notice::AutoBinSendCancelled => tr!(as_::AUTOBIN_SEND_CANCELED),
        Notice::AutoBinReceiveOk => tr!(ar::AUTOBIN_OK),
        Notice::AutoBinReceiveOkWithoutCrc => tr!(ar::AUTOBIN_OK_WITHOUT_CRC),
        Notice::AutoBinCrcError => tr!(ar::AUTOBIN_CRC_ERR),
        Notice::AutoBinReceiveCancelled => tr!(ar::AUTOBIN_CANCELED),
        Notice::DidaditSendOk => tr!(ds::DIDADIT_SEND_OK),
        Notice::DidaditSendAborted => tr!(ds::DIDADIT_SEND_ABORT),
        Notice::DidaditReceiveOk => tr!(dr::DIDADIT_RECEIVE_OK),
        Notice::DidaditReceiveAborted => tr!(dr::DIDADIT_RECEIVE_ABORT),
        Notice::YappSendOk => tr!(ys::YAPP_SEND_OK),
        Notice::YappSendAborted => tr!(ys::YAPP_SEND_ABORT),
        Notice::YappReceiveOk => tr!(yr::YAPP_RECEIVE_OK),
        Notice::YappReceiveAborted => tr!(yr::YAPP_RECEIVE_ABORT),
        Notice::TextSendCancelled => tr!(i18n::text_send::TEXT_FILE_SEND_CANCELED),
        Notice::LineReceiveOk(k) => {
            tr!(line(k, sr::S7_PLUS_RECEIVE_OK, gr::GO_TEXT_RECEIVE_OK))
        }
        Notice::LineReceiveError(k) => {
            tr!(line(k, sr::S7_PLUS_RECEIVE_ERROR, gr::GO_TEXT_RECEIVE_ERROR))
        }
        Notice::LineReceiveNotSaved(k) => {
            tr!(line(k, sr::RECEIVED_FILE_NOT_SAVED, gr::RECEIVED_FILE_NOT_SAVED))
        }
        Notice::BinSplitHeaderInvalid => tr!(R::HEADER_INVALID_OR_TOO_SHORT),
        Notice::BinSplitWrongHeaderData => tr!(R::WRONG_DATA_IN_HEADER),
        _ => return None,
    })
}

/// The text of a notice that the file `name` has gone or come over whole, with the name: both
/// stations know it. (Where the file is stored only the console of its receiver tells.)
fn done_text(n: &Notice, name: &str) -> Option<String> {
    let done = matches!(
        n,
        Notice::AutoBinSendOk
            | Notice::AutoBinReceiveOk
            | Notice::AutoBinReceiveOkWithoutCrc
            | Notice::DidaditSendOk
            | Notice::DidaditReceiveOk
            | Notice::YappSendOk
            | Notice::YappReceiveOk
            | Notice::LineReceiveOk(_)
    );
    // the other station names the file: no line end or other control character of it goes out
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    if !done || name.is_empty() {
        return None;
    }
    let text = simple_text(n)?;
    Some(tr!(R::TRANSFER_OF, text.trim_end_matches('.'), name))
}

/// A notice of the transfer of the file `name` as text for a remote terminal (without
/// `<Paxon>: ` and line end).
fn notice_text(n: &Notice, name: &str) -> String {
    done_text(n, name)
        .or_else(|| simple_text(n).map(str::to_string))
        .unwrap_or_else(|| prompt_text(n))
}

/// A notice of a transfer as status text in the console.
pub fn prompt_text(n: &Notice) -> String {
    let path = |p: &std::path::Path| p.display().to_string();
    match n {
        Notice::DidaditError(e) => tr!(i18n::didadit_receive::RECEIVED_ERR, e.as_str()),
        Notice::YappReason(e) => format!("{}\r", tr!(i18n::yapp_receive::YAPP_REASON, e.as_str())),
        Notice::LineReceiveSaved(k, p) => {
            let saved = match k {
                LineKind::SevenPlus => i18n::seven_plus_receive::RECEIVED_FILE_SAVED,
                LineKind::GoText => i18n::gotext_receive::RECEIVED_FILE_SAVED,
            };
            format!("{}\r{}", tr!(saved), p.display())
        }
        Notice::WriteError(e) => format!("{e}\r"),
        Notice::NoSpace(p) => tr!(R::NO_SPACE, path(p)),
        Notice::FileSaved(p) => tr!(R::FILE_SAVED, path(p)),
        Notice::SaveError { target, kept } => tr!(R::ERROR_SAVING_FILE, path(target), path(kept)),
        Notice::CreateFolderError(d) => tr!(R::ERROR_CREATING_FOLDER, path(d)),
        Notice::BinSplitPartCrcError { name, part, count } => {
            format!("{}\r", tr!(R::CRC_ERROR, name.as_str(), *part, *count))
        }
        Notice::BinSplitPartReceived { part, name } => {
            format!("{}\r", tr!(R::PART_RECEIVED, *part, name.as_str()))
        }
        Notice::BinSplitPartsMissing(missing) => format!(
            "{}\r{} {}\r{} {}\r",
            tr!(R::PARTS_MISSING),
            tr!(R::DEC),
            transfer::parts_as_string(missing, false),
            tr!(R::HEX),
            transfer::parts_as_string(missing, true)
        ),
        Notice::BinSplitAllParts => format!("{}\r\r", tr!(R::ALL_PARTS_AVAILABLE)),
        Notice::BinSplitAccumulatedCrcError(part) => tr!(R::ERROR_IN_ACCUMULATED_CRC, *part),
        Notice::BinSplitFolderError(d) => {
            tr!(R::RECEIVED_FILE_NOT_SAVED_FOLDER_COULD_NOT_CREATE_FOLDER, path(d))
        }
        Notice::BinSplitCannotOpenTarget(p) => tr!(R::CANNOT_OPEN_DESTINATION_FILE, path(p)),
        Notice::BinSplitWriteError(p) => tr!(R::ERROR_WRITING_DESTINATION_FILE, path(p)),
        Notice::BinSplitCannotDeleteFile(p, e) => tr!(R::CANNOT_DELETE_FILE, path(p), e.as_str()),
        Notice::BinSplitCannotDeletePart(p) => tr!(R::CANNOT_DELETE_PART, path(p)),
        Notice::BinSplitSaved(p) => tr!(R::RECEIVED_FILE_SAVED, path(p)),
        Notice::Joined(v) => v.iter().map(prompt_text).collect(),
        Notice::AutoBinSendOk
        | Notice::AutoBinSendCancelled
        | Notice::AutoBinReceiveOk
        | Notice::AutoBinReceiveOkWithoutCrc
        | Notice::AutoBinCrcError
        | Notice::AutoBinReceiveCancelled
        | Notice::DidaditSendOk
        | Notice::DidaditSendAborted
        | Notice::DidaditReceiveOk
        | Notice::DidaditReceiveAborted
        | Notice::YappSendOk
        | Notice::YappSendAborted
        | Notice::YappReceiveOk
        | Notice::YappReceiveAborted
        | Notice::TextSendCancelled
        | Notice::LineReceiveOk(_)
        | Notice::LineReceiveError(_)
        | Notice::LineReceiveNotSaved(_)
        | Notice::BinSplitHeaderInvalid
        | Notice::BinSplitWrongHeaderData => format!("{}\r", simple_text(n).unwrap_or_default()),
    }
}

/// What became of decoding a received 7Plus file, as status text in the console.
pub fn seven_plus_text(o: &transfer::SevenPlusOutcome) -> String {
    use i18n::seven_plus_receive as S;
    use transfer::SevenPlusOutcome as O;
    let path = |p: &std::path::Path| p.display().to_string();
    let mut s = match o {
        O::Missing { name, missing } => {
            tr!(S::PARTS_MISSING, name.as_str(), transfer::parts_as_string(missing, false))
        }
        O::Decoded { file, .. } => tr!(S::DECODED, path(file)),
        O::Damaged { name, lines, err_file: Some(e) } => {
            tr!(S::DAMAGED, name.as_str(), *lines, path(e))
        }
        O::Damaged { name, lines, err_file: None } => {
            tr!(S::DAMAGED_NO_REPORT, name.as_str(), *lines)
        }
        O::HeaderCorrupted { file } => tr!(S::HEADER_CORRUPTED, path(file)),
        O::CorrectionInvalid { file } => tr!(S::CORRECTION_INVALID, path(file)),
        O::WriteError { file, error } => tr!(S::WRITE_ERROR, path(file), error.as_str()),
        O::Requested { name, lines, cor_file } => {
            tr!(S::LINES_REQUESTED, name.as_str(), *lines, path(cor_file))
        }
        O::OriginalMissing { name, lines } => tr!(S::ORIGINAL_MISSING, name.as_str(), *lines),
        O::OriginalChanged { file } => tr!(S::ORIGINAL_CHANGED, path(file)),
        O::ReportInvalid { file } => tr!(S::REPORT_INVALID, path(file)),
    };
    s.push('\r');
    if let O::Decoded { not_deleted, .. } = o {
        for p in not_deleted {
            s.push_str(&tr!(S::PART_NOT_DELETED, path(p)));
            s.push('\r');
        }
    }
    s
}

/// Why a file to send could not be prepared, in the program's language.
pub fn prepare_error_text(e: &PrepareError) -> String {
    use i18n::send_file_prepare as P;
    match e {
        PrepareError::TooLarge => tr!(P::FILE_TOO_LARGE).to_string(),
        PrepareError::Part(n, e) => tr!(P::PART_FILE_ERROR, n.as_str(), e.to_string()),
        PrepareError::ShortRead(n) => tr!(P::PART_FILE_ERROR, n.as_str(), tr!(P::READ_ERROR)),
        PrepareError::Io(e) => e.to_string(),
    }
}

/// The connection as the transfers see it.
fn context(shared: &Shared, info: &ConnectionInfo) -> transfer::Context {
    let s = shared.settings();
    transfer::Context {
        call: info.call.clone(),
        remote_terminal: is_terminal(info.station_type),
        remote_box: info.station_type == StationType::Box,
        remote_paxon: info.paxon,
        stream: info.stream,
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
            work: None,
            storing: false,
            decoding: None,
        }
    }

    /// A transfer the other station has started with a header line of `kind`.
    pub fn receive(shared: Arc<Shared>, kind: Kind, info: &ConnectionInfo) -> TransferProtocol {
        let ctx = context(&shared, info);
        let _ = portable::fs::create_dir_all(&ctx.incomplete_dir);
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
                io.sound(SoundEvent::TransferError);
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
    fn apply(&mut self, mut out: Output, io: &mut ProtocolIo) -> Flow {
        let work = out.work.take();
        let mut saved = Vec::new();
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
                        io.echo(&paxcore::text::decode_for_console(&text));
                    }
                }
                // shown always
                Action::ShowSent(b) => {
                    io.display(&paxcore::text::decode_for_console(&b), OutputKind::Sent)
                }
                Action::ShowReceived(b) => {
                    io.display(&paxcore::text::decode_for_console(&b), OutputKind::Received)
                }
                Action::Prompt(n) => {
                    let done = done_text(&n, &self.file_name).map(|t| t + "\r");
                    io.prompt(&done.unwrap_or_else(|| prompt_text(&n)));
                }
                // in code page 1252, as all text Paxon sends (it went out as UTF-8 before)
                Action::SendNotice { notice, new_line } => {
                    let cr = if new_line { "\r" } else { "" };
                    let text = format!(
                        "{cr}{}{}\r",
                        transfer::REMOTE_PROMPT,
                        notice_text(&notice, &self.file_name)
                    );
                    let b = paxcore::text::encode(&text);
                    io.send(&b);
                    io.echo(&paxcore::text::decode_for_console(&b));
                }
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
                    io.sound(event);
                }
                Action::Saved(p) => {
                    if let Some(n) = p.file_name() {
                        self.file_name = n.to_string_lossy().into_owned();
                    }
                    saved.push(p);
                }
            }
        }
        self.decode(saved);
        let Some(end) = out.end else {
            // after the actions, in a thread: the MD5 of a large file or combining BinSplit
            // parts would hold up the core
            if let Some(w) = work {
                self.storing = matches!(w, Work::Combine(_));
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(w.run());
                });
                self.work = Some(rx);
            }
            return Flow::Continue;
        };
        self.state = State::Idle;
        self.work = None;
        self.progress = TransferProgress::default();
        io.progress(None);
        // cancelled on this side: the channel is free for typed text, but what the sender
        // still sends of the file is no text
        if let Some(d) = end.drain {
            io.set_can_cancel(false);
            self.state = State::Draining(d);
            self.wake(io);
            return Flow::Continue;
        }
        self.text_again(end.leftover, io)
    }

    /// The file is over: `rest`, what came behind it, belongs to the text stream.
    fn text_again(&mut self, rest: Vec<u8>, io: &mut ProtocolIo) -> Flow {
        // the report on a 7Plus file comes before the text after it
        if self.decoding.is_some() {
            io.set_can_cancel(false);
            self.pending = rest;
            self.state = State::Decoding;
            self.wake(io);
            return Flow::Continue;
        }
        if !rest.is_empty() {
            io.pass_back(&rest);
        }
        Flow::Done
    }

    /// Decodes received 7Plus files, and answers error reports on files sent, in a thread: each
    /// reads all parts of its file, which would hold up the core. One at a time in the whole
    /// program: two would decode the same parts.
    fn decode(&mut self, files: Vec<std::path::PathBuf>) {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let s = self.shared.settings();
        if files.is_empty() || !s.decode_7plus {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let outcomes = files.iter().filter_map(|p| {
                transfer::decode_7plus(p, s.delete_7plus_parts).or_else(|| {
                    let sent = s.folders.data.as_deref().map(crate::sent::files);
                    transfer::answer_7plus_report(p, &sent.unwrap_or_default())
                })
            });
            let _ = tx.send(outcomes.collect());
        });
        self.decoding = Some(rx);
    }

    /// Reports the files decoded; false while they are not.
    fn decoded(&mut self, io: &mut ProtocolIo) -> bool {
        let Some(rx) = &self.decoding else { return true };
        match rx.try_recv() {
            Ok(outcomes) => {
                for o in &outcomes {
                    io.prompt(&seven_plus_text(o));
                    if let transfer::SevenPlusOutcome::Requested { name, lines, cor_file } = o {
                        let file = cor_file.to_string_lossy().into_owned();
                        io.correction(name.clone(), *lines as u32, file);
                    }
                }
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {}
        }
        self.decoding = None;
        true
    }

    fn wake(&self, io: &mut ProtocolIo) {
        let d = match &self.state {
            State::Running(t) if t.wants_send_ready() || self.work.is_some() => SEND_POLL,
            State::Starting(_) | State::Queued(_) | State::Decoding => SEND_POLL,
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
                // the header line first (Send_Init for YAPP), then what came with it
                let n = match kind {
                    Kind::Yapp => transfer::YAPP_START.len().min(data.len()),
                    _ => data.iter().position(|&b| b == b'\r').map_or(data.len(), |i| i + 1),
                };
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
            s @ (State::Starting(_) | State::Queued(_) | State::Decoding) => {
                // the send module reads it once it runs; after decoding it is text
                self.state = s;
                self.pending.extend_from_slice(data);
                Flow::Continue
            }
            State::Draining(mut d) => {
                let drained = d.receive(data, now);
                self.state = State::Draining(d);
                match drained {
                    Drained::More => Flow::Continue,
                    Drained::Typed(b) => {
                        io.display(&paxcore::text::decode_for_console(&b), OutputKind::Received);
                        Flow::Continue
                    }
                    Drained::Over(rest) => {
                        self.state = State::Idle;
                        self.text_again(rest, io)
                    }
                }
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
            State::Decoding => {
                if self.decoded(io) {
                    return self.after_end(io);
                }
                self.state = State::Decoding;
                self.wake(io);
                return Flow::Continue;
            }
            State::Draining(mut d) => {
                if d.is_quiet(io.frack(), now) {
                    return self.text_again(Vec::new(), io);
                }
                self.state = State::Draining(d);
                self.wake(io);
                return Flow::Continue;
            }
            s => self.state = s,
        }
        if matches!(self.state, State::Starting(_)) && self.started(io) == Flow::Done {
            return Flow::Done;
        }
        let mut flow = Flow::Continue;
        // the work the transfer asked for is done
        if let Some(rx) = &self.work {
            match rx.try_recv() {
                Ok(done) => {
                    self.work = None;
                    self.storing = false;
                    if let State::Running(t) = &mut self.state {
                        let out = t.work_done(done, now);
                        if self.apply(out, io) == Flow::Done {
                            return Flow::Done;
                        }
                    }
                }
                Err(TryRecvError::Empty) => {}
                // (the work went wrong: the transfer waits until it is cancelled)
                Err(TryRecvError::Disconnected) => {
                    self.work = None;
                    self.storing = false;
                }
            }
        }
        // more to send while the link has room
        let window = SEND_WINDOW.max(io.window() - 1);
        for _ in 0..window {
            let State::Running(t) = &mut self.state else {
                break;
            };
            // the end of a file sent: once all of it is acknowledged
            let room = if t.waits_for_link() { 1 } else { window };
            if !t.wants_send_ready() || io.queued() >= room {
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
        let taken = match &mut self.state {
            State::Running(t) => match t.user_text(data) {
                Some(out) => {
                    // the end of a transfer here does not end the protocol before the core asks
                    let _ = self.apply(out, io);
                    true
                }
                None => false,
            },
            State::Draining(d) => {
                d.user_text();
                io.send(data);
                true
            }
            State::Decoding => {
                io.send(data);
                true
            }
            _ => false,
        };
        self.wake(io);
        taken
    }

    /// Ends the file being transferred as cancelled; the files
    /// still queued follow. A file being prepared ends so once it is ready.
    fn cancel(&mut self, io: &mut ProtocolIo) -> Flow {
        match &mut self.state {
            State::Running(t) => {
                let out = t.cancel();
                let done = out.end.is_some() || t.is_done();
                let flow = self.apply(out, io);
                let draining = matches!(self.state, State::Draining(_));
                if done && !draining { Flow::Done } else { flow }
            }
            State::Starting(_) | State::Queued(_) => {
                self.cancel_pending = true;
                Flow::Continue
            }
            State::Decoding => self.after_end(io),
            State::Header(_) | State::Draining(_) | State::Idle => Flow::Done,
        }
    }

    fn disconnected(&mut self, io: &mut ProtocolIo) {
        // the checksum thread stops; a part file goes with its job
        self.stop.store(true, Ordering::Relaxed);
        let work = self.work.take();
        let storing = std::mem::take(&mut self.storing);
        // A file being stored is stored first, and its end is told as if storing had been
        // done before the link ended: the notices, where the file is, the sound. (A file
        // that is only checked (MD5) ends with the link.)
        if storing
            && let Some(done) = work.and_then(|rx| rx.recv().ok())
            && let State::Running(t) = &mut self.state
        {
            let out = t.work_done(done, Instant::now());
            let _ = self.apply(out, io);
        }
        if let State::Running(t) = &mut self.state {
            let mut out = t.disconnected();
            if let Some(work) = out.work.take() {
                // files complete before the one that was cut off are stored now
                let _ = self.apply(out, io);
                if let State::Running(t) = &mut self.state {
                    let out = t.work_done(work.run(), Instant::now());
                    let _ = self.apply(out, io);
                }
            } else if storing {
                // storing went wrong: the end all the same, with what came meanwhile; any other
                // transfer ends without a word, the disconnect tells it
                let _ = self.apply(out, io);
            }
        }
        // decoding is mostly done by now; a long one goes on without a report
        if let Some(outcomes) =
            self.decoding.take().and_then(|rx| rx.recv_timeout(DECODE_WAIT).ok())
        {
            outcomes.iter().for_each(|o| io.prompt(&seven_plus_text(o)));
        }
        if matches!(self.state, State::Decoding) {
            let _ = self.after_end(io);
        }
        self.state = State::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ExtSettings, Folders};
    use paxcore::SendFile;
    use paxcore::testing::ch;
    use std::collections::VecDeque;

    /// So often a test looks every 10 ms whether something in a thread is done: a busy computer
    /// takes seconds for a file.
    const WAITS: u32 = 3000;

    /// Program parts; received files go to `dir/received`, not to the user's documents.
    fn shared(dir: &std::path::Path) -> Arc<Shared> {
        let mut c = config::Config::default();
        c.files.receive = dir.join("received").to_string_lossy().into_owned();
        Arc::new(Shared::new(
            stationdb::StationDatabase::from_entries([]),
            ExtSettings::new(&c, Folders::new(&c.files, Some(dir))),
        ))
    }

    /// Polls `p` until it is done; the sounds it asked for meanwhile.
    fn poll_to_end(
        p: &mut TransferProtocol,
        info: &ConnectionInfo,
        q: &mut VecDeque<Vec<u8>>,
    ) -> Option<Vec<SoundEvent>> {
        let mut heard = Vec::new();
        for _ in 0..WAITS {
            let mut io = ProtocolIo::detached(info, q);
            let flow = p.poll(&mut io);
            heard.extend(io.sounds());
            if flow == Flow::Done {
                return Some(heard);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    /// A file that cannot be opened when its turn comes: a message and the error sound.
    #[test]
    fn a_file_that_cannot_start_sounds_the_error() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let job = SendJob::new(dir.path().join("weg.txt"), transfer::Protocol::Didadit);
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        let heard = poll_to_end(&mut p, &info, &mut q).expect("done");
        assert_eq!(heard, [SoundEvent::TransferError]);
    }

    /// A file goes out as far as the link takes it: seven pieces at least, the whole window of
    /// a link with a longer one (modulo 128).
    #[test]
    fn a_file_fills_the_window_of_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let path = dir.path().join("a.txt");
        portable::fs::write(&path, vec![b'x'; 40_000]).unwrap();
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        for (window, pieces) in [(8, 7), (33, 32)] {
            let job = SendJob::new(&path, transfer::Protocol::Text);
            let mut p = TransferProtocol::send(shared.clone(), job, &info);
            let mut q = VecDeque::new();
            for _ in 0..WAITS {
                let mut io = ProtocolIo::detached(&info, &mut q).with_window(window);
                assert_eq!(p.poll(&mut io), Flow::Continue);
                if !q.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!((pieces..=pieces + 1).contains(&q.len()), "{window}: {}", q.len());
        }
    }

    /// Stop while the file is prepared: once it is ready it ends as cancelled (ABORT block,
    /// cancel sound) instead of being dropped without a word.
    #[test]
    fn stop_while_preparing_cancels_once_ready() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let path = dir.path().join("a.txt");
        portable::fs::write(&path, vec![b'x'; 4000]).unwrap();
        let job = SendJob::new(&path, transfer::Protocol::Didadit);
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        assert_eq!(p.send_name().as_deref(), Some("a.txt"));
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.cancel(&mut io), Flow::Continue);
        let mut heard = io.sounds();
        heard.extend(poll_to_end(&mut p, &info, &mut q).expect("done"));
        // the header, INFO, then the ABORT block
        assert_eq!(q.front().map(Vec::as_slice), Some(&b"#DIDADIT#\r"[..]));
        let abort = q.iter().any(|p| {
            p.len() > 2
                && p[0] == 0xC0
                && transfer::didadit_decode_block(&p[1..p.len() - 1])
                    .is_some_and(|b| b.id == transfer::didadit_proto::BLOCK_ABORT)
        });
        assert!(abort, "{q:?}");
        assert!(heard.contains(&SoundEvent::TransferCancel), "{heard:?}");
    }

    /// Cancelled, a reception stays in the way of the rest of the file, but not of typed text;
    /// text of the other station ends it, and so does a second Stop.
    #[test]
    fn the_rest_of_a_cancelled_reception_is_held_back() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let start = || {
            let mut q = VecDeque::new();
            let mut p = TransferProtocol::receive(shared.clone(), Kind::AutoBin, &info);
            let mut io = ProtocolIo::detached(&info, &mut q);
            assert_eq!(p.receive(b"#BIN#5000#|1#x.bin\r", &mut io), Flow::Continue);
            assert_eq!(p.receive(&[0xE5; 256], &mut io), Flow::Continue);
            assert_eq!(p.cancel(&mut io), Flow::Continue);
            assert_eq!(io.sounds(), [SoundEvent::TransferStart, SoundEvent::TransferCancel]);
            assert!(q.contains(&b"#ABORT#\r".to_vec()), "{q:?}");
            p
        };
        let mut p = start();
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(&[0xE5; 256], &mut io), Flow::Continue);
        assert_eq!(p.poll(&mut io), Flow::Continue);
        assert!(p.user_text(b"dir\r", &mut io));
        assert_eq!(io.passed_back(), b"");
        assert_eq!(p.receive(b"DB0ABC>\r", &mut io), Flow::Done);
        assert_eq!(io.passed_back(), b"DB0ABC>\r");
        assert_eq!(q, [b"dir\r".to_vec()]);

        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(start().cancel(&mut io), Flow::Done);
    }

    /// An error report on a file sent with 7Plus: the correction file is there, told in the
    /// console and to the windows, and nothing is sent; one on another file is only told.
    #[test]
    fn an_error_report_offers_the_correction() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let received = dir.path().join("received");
        portable::fs::create_dir_all(&received).unwrap();
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let original = dir.path().join("bild.jpg");
        portable::fs::write(&original, vec![7u8; 1000]).unwrap();
        // "bild.jpg" sent before, then a report for its line 2, with the CRC over its lines
        let report = |name: &str| {
            let body = format!("7PLUS error report: {name} 011 1000\n01\n002 FFF\n[0]\n00\n");
            let crc = transfer::crc16(body.as_bytes(), 0);
            let stem = name.split('.').next().unwrap();
            let t = format!(" go_text. {stem}.ERR\n{body}CRC {crc:04X}\n stop_text.\n");
            t.replace('\n', "\r").into_bytes()
        };
        let receive = |text: &[u8]| {
            let mut q = VecDeque::new();
            let mut p = TransferProtocol::receive(shared.clone(), Kind::GoText, &info);
            let mut io = ProtocolIo::detached(&info, &mut q);
            let mut flow = p.receive(text, &mut io);
            let (mut shown, mut told) = (io.shown(), io.corrections());
            for _ in 0..WAITS {
                if flow == Flow::Done {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                let mut io = ProtocolIo::detached(&info, &mut q);
                flow = p.poll(&mut io);
                shown.push_str(&io.shown());
                told.extend(io.corrections());
            }
            assert_eq!(flow, Flow::Done);
            // (that the report has arrived is told the station, as with any GoText)
            assert!(!q.iter().flatten().any(|&b| b == b'7'), "{q:?}");
            (shown, told)
        };
        let (shown, told) = receive(&report("BILD.JPG"));
        assert!(shown.contains("nicht mit 7Plus gesendet") && told.is_empty(), "{shown}");
        let send = SendFile {
            source: paxcore::SendSource::File { path: original, parts: None },
            protocol: paxcore::SendProtocol::SevenPlus,
            text_before: None,
            text_after: None,
            part_kb: None,
        };
        assert!(crate::sendfile::protocols(&shared, send, &info, dir.path()).is_ok());
        let (shown, told) = receive(&report("BILD.JPG"));
        let cor = received.join("bild.cor");
        assert!(shown.contains("bild.cor"), "{shown}");
        assert_eq!(told, [("bild.jpg".into(), 1, cor.to_string_lossy().into_owned())]);
        let text = portable::fs::read(&cor).unwrap();
        assert!(text.starts_with(b" go_text. BILD.COR"));
    }

    /// What arrives while the file is prepared goes to the send module once it runs.
    #[test]
    fn data_received_while_preparing_waits_for_the_send() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let path = dir.path().join("b.txt");
        portable::fs::write(&path, vec![b'y'; 2000]).unwrap();
        let job = SendJob::new(&path, transfer::Protocol::AutoBin);
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut p = TransferProtocol::send(shared, job, &info);
        // the receiver refuses before the header is out: the refusal belongs to the send
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b"#NO#\r", &mut io), Flow::Continue);
        let mut heard = io.sounds();
        heard.extend(poll_to_end(&mut p, &info, &mut q).expect("#NO# did not end the send"));
        assert!(heard.contains(&SoundEvent::TransferError), "{heard:?}");
    }

    /// A part file is deleted when the connection ends while its checksum is computed.
    #[test]
    fn disconnect_while_preparing_deletes_the_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let src = dir.path().join("gross.bin");
        portable::fs::write(&src, vec![7u8; 12 * 1024]).unwrap();
        let mut pre = transfer::Preprocessor::new(&src, transfer::Protocol::Didadit);
        pre.size_per_part = 5;
        pre.temp_dir = dir.path().join("tmp");
        let jobs = pre.prepare().unwrap();
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut q = VecDeque::new();
        let mut ps: Vec<TransferProtocol> =
            jobs.into_iter().map(|j| TransferProtocol::send(shared.clone(), j, &info)).collect();
        let mut io = ProtocolIo::detached(&info, &mut q);
        let _ = ps[0].poll(&mut io);
        for p in &mut ps {
            p.disconnected(&mut ProtocolIo::detached(&info, &mut q));
        }
        drop(ps);
        let count = || portable::fs::read_dir(dir.path().join("tmp")).unwrap().count();
        for _ in 0..WAITS {
            if count() == 0 {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("part files left: {}", count());
    }

    /// The notices of the transfers are worded as the transfers worded them before (the
    /// program's language, German in the tests): in the console and on the air.
    #[test]
    fn notices_are_worded_as_before() {
        use std::path::PathBuf;
        let p = PathBuf::from("x.bin");
        assert_eq!(prompt_text(&Notice::AutoBinCrcError), "Autobin-Empfang CRC-Fehler.\r");
        assert_eq!(prompt_text(&Notice::DidaditError("102 x".into())), "Empfange ERR: 102 x");
        assert_eq!(
            prompt_text(&Notice::LineReceiveSaved(LineKind::GoText, p.clone())),
            "Empfangene Datei gespeichert:\rx.bin"
        );
        assert_eq!(
            prompt_text(&Notice::FileSaved(p.clone())),
            "Empfangene Datei gespeichert:\rx.bin"
        );
        let joined = Notice::Joined(vec![
            Notice::BinSplitPartReceived { part: 2, name: "a.zip".into() },
            Notice::BinSplitPartsMissing(vec![true, false, true, true]),
        ]);
        assert_eq!(
            prompt_text(&joined),
            "Teil 2 von a.zip empfangen.\rFolgende Teile fehlen noch:\rdez: 1, 3..4\rhex: 01, 03..04\r"
        );
        let joined = Notice::Joined(vec![
            Notice::BinSplitPartReceived { part: 1, name: "a.zip".into() },
            Notice::BinSplitAllParts,
            Notice::BinSplitSaved(p.clone()),
        ]);
        assert_eq!(
            prompt_text(&joined),
            "Teil 1 von a.zip empfangen.\rAlle Teile verfügbar. Kombiniere...\r\r\
             Empfangene Datei gespeichert:\rx.bin\r"
        );
        let ok = |name| notice_text(&Notice::DidaditReceiveOk, name);
        assert_eq!(ok("Antenne.jpg"), "Didadit-Empfang ok: Antenne.jpg");
        assert_eq!(ok("a\r//quit\r.jpg"), "Didadit-Empfang ok: a//quit.jpg");
        assert_eq!(ok(""), "Didadit-Empfang ok.");
        let aborted = notice_text(&Notice::DidaditReceiveAborted, "Antenne.jpg");
        assert_eq!(aborted, "Didadit-Empfang abgebrochen.");
        assert_eq!(
            prompt_text(&Notice::YappReason("No space left".into())),
            "YAPP, Meldung der Gegenstation: No space left\r"
        );

        // to a terminal: "<Paxon>: " and the text, in code page 1252 (no longer UTF-8)
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut t = TransferProtocol::receive(shared, Kind::GoText, &info);
        t.file_name = "x.bin".into();
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        let out = Output {
            actions: vec![
                Action::SendNotice { notice: Notice::AutoBinReceiveOkWithoutCrc, new_line: false },
                Action::SendNotice { notice: Notice::DidaditSendAborted, new_line: true },
            ],
            ..Output::default()
        };
        assert_eq!(t.apply(out, &mut io), Flow::Continue);
        // shown as sent
        assert!(io.shown().contains("ohne CRC-Prüfung"), "{:?}", io.shown());
        let sent: Vec<u8> = q.iter().flatten().copied().collect();
        assert_eq!(
            sent,
            b"<Paxon>: Autobin-Empfang ok (ohne CRC-Pr\xFCfung): x.bin\r\r<Paxon>: Didadit-Senden abgebrochen.\r"
        );
    }

    /// The reasons a file to send was not prepared, as before.
    #[test]
    fn prepare_errors_are_worded_as_before() {
        assert_eq!(prepare_error_text(&PrepareError::TooLarge), "Datei zu groß");
        assert_eq!(
            prepare_error_text(&PrepareError::ShortRead("a.b01".into())),
            "Die Teildatei \"a.b01\" kann nicht angelegt werden, das Senden wird abgebrochen:\r\
             Lesefehler"
        );
    }

    /// A received file is stored in a thread: the transfer ends once it is, and what came
    /// meanwhile is text again.
    #[test]
    fn a_received_file_is_stored_beside_the_core() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let reception = shared.settings().folders.reception.clone();
        let info = ConnectionInfo {
            channel: ch(1),
            call: "DL1ABC".into(),
            station_type: StationType::Terminal,
            ..Default::default()
        };
        let mut p = TransferProtocol::receive(shared, Kind::AutoBin, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b"#BIN#5#x.bin\rhel", &mut io), Flow::Continue);
        // the last bytes: the file is complete and stored in a thread
        assert_eq!(p.receive(b"lo", &mut io), Flow::Continue);
        assert!(p.work.is_some());
        // both stations are told which file it was
        assert!(io.shown().contains("ok (ohne CRC-Prüfung): x.bin"), "{:?}", io.shown());
        assert_eq!(p.receive(b"text\r", &mut io), Flow::Continue);
        let mut done = false;
        for _ in 0..WAITS {
            let mut io = ProtocolIo::detached(&info, &mut q);
            if p.poll(&mut io) == Flow::Done {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(done);
        assert_eq!(portable::fs::read(reception.join("x.bin")).unwrap(), b"hello");
    }

    /// The link ends while a received file is stored: it is stored, and its end is shown as
    /// if storing had been done before (the notice, where it is, what came meanwhile).
    #[test]
    fn a_file_stored_while_the_link_ends_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let reception = shared.settings().folders.reception.clone();
        assert!(reception.starts_with(dir.path()));
        portable::fs::create_dir_all(&reception).unwrap();
        // the name is taken: the file is stored under another one, which the end tells
        portable::fs::write(reception.join("x.bin"), b"old").unwrap();
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut p = TransferProtocol::receive(shared, Kind::AutoBin, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b"#BIN#5#x.bin\rhello", &mut io), Flow::Continue);
        assert!(p.work.is_some());
        assert_eq!(p.receive(b"text\r", &mut io), Flow::Continue);
        let mut io = ProtocolIo::detached(&info, &mut q);
        p.disconnected(&mut io);
        let shown = io.shown();
        assert!(shown.contains("Empfangene Datei gespeichert"), "{shown:?}");
        assert!(shown.contains("text"), "{shown:?}");
        assert_ne!(p.file_name, "x.bin");
        assert_eq!(portable::fs::read(reception.join(&p.file_name)).unwrap(), b"hello");
        assert!(p.work.is_none() && matches!(p.state, State::Idle));
    }

    /// The link ends in the second file of a YAPP transfer: the first one is stored and told.
    #[test]
    fn a_file_complete_before_the_link_ends_is_stored() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let reception = shared.settings().folders.reception.clone();
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut p = TransferProtocol::receive(shared, Kind::Yapp, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        let start = [&b"\x05\x01\x01\x08a.txt\x005\0"[..], b"\x02\x05hello\x03\x01"].concat();
        assert_eq!(p.receive(&start, &mut io), Flow::Continue);
        assert_eq!(p.receive(b"\x01\x08b.txt\x005\0\x02\x02he", &mut io), Flow::Continue);
        let mut io = ProtocolIo::detached(&info, &mut q);
        p.disconnected(&mut io);
        assert!(io.shown().contains("Empfangene Datei gespeichert"), "{:?}", io.shown());
        assert_eq!(portable::fs::read(reception.join("a.txt")).unwrap(), b"hello");
        let sent: Vec<&[u8]> = q.iter().map(Vec::as_slice).collect();
        assert_eq!(sent, [&b"\x06\x01"[..], b"\x06\x02", b"\x06\x03", b"\x06\x02"]);
    }

    /// An error report, complete, and a second file that ends here in the middle: the rest of
    /// it is held back, then comes what became of the report, and the text after both.
    #[test]
    fn a_report_is_told_after_the_rest_of_the_next_file() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut p = TransferProtocol::receive(shared, Kind::Yapp, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        let body = "7PLUS error report: BILD.JPG 011 1000\n01\n002 FFF\n[0]\n00\n";
        let report = format!("{body}CRC {:04X}\n", transfer::crc16(body.as_bytes(), 0));
        let mut data = format!("\x05\x01\x01\x0CBILD.ERR\0{}\0", report.len()).into_bytes();
        data.extend_from_slice(&[2, report.len() as u8]);
        data.extend_from_slice(report.as_bytes());
        // the second file gets longer than announced
        data.extend_from_slice(b"\x03\x01\x01\x08b.txt\x002\0\x02\x05hello");
        assert_eq!(p.receive(&data, &mut io), Flow::Continue);
        for _ in 0..WAITS {
            if matches!(p.state, State::Draining(_)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            assert_eq!(p.poll(&mut ProtocolIo::detached(&info, &mut q)), Flow::Continue);
        }
        let mut io = ProtocolIo::detached(&info, &mut q);
        let mut flow = p.receive(b"DB0ABC>\r", &mut io);
        let mut shown = io.shown();
        for _ in 0..WAITS {
            if flow == Flow::Done {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            let mut io = ProtocolIo::detached(&info, &mut q);
            flow = p.poll(&mut io);
            shown.push_str(&io.shown());
        }
        assert_eq!(flow, Flow::Done);
        let told = shown.find("nicht mit 7Plus gesendet").expect(&shown);
        assert!(shown.ends_with("DB0ABC>\n") && told < shown.len() - 8, "{shown:?}");
    }

    /// GoText reports no progress for the status bar.
    #[test]
    fn gotext_shows_no_progress() {
        let dir = tempfile::tempdir().unwrap();
        let shared = shared(dir.path());
        let info = ConnectionInfo { channel: ch(1), call: "DL1ABC".into(), ..Default::default() };
        let mut p = TransferProtocol::receive(shared, Kind::GoText, &info);
        let mut q = VecDeque::new();
        let mut io = ProtocolIo::detached(&info, &mut q);
        assert_eq!(p.receive(b" go_text. info.txt\rZeile\r", &mut io), Flow::Continue);
        assert!(!matches!(p.state, State::Running(ref t) if t.shows_progress()));
        assert_eq!(p.progress, TransferProgress::default());
    }
}
