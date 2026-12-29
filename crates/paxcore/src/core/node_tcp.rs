//! The links of the node over TCP ([`node::Action::Dial`]: other servers of its convers): one
//! thread connects and reads, another one writes; what they have to tell comes as
//! [`Input::NodeTcp`].

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use super::Input;

/// The time to reach the server.
const CONNECT: Duration = Duration::from_secs(20);
/// Bytes that wait to be sent at most, and those of a frame: the node counts the room in these.
const QUEUE: usize = 16 * 1024;
const FRAME: usize = ax25::MAX_INFO;
/// Bytes read at a time; the next ones once the core has taken them.
const CHUNK: usize = 4096;

/// What has become of a link.
#[derive(Debug)]
pub(crate) enum TcpEvent {
    Up,
    Data(Vec<u8>),
    Down,
}

/// What the core and the threads of a link share.
#[derive(Debug, Default)]
pub(crate) struct Line {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    /// One for all threads: Windows at times takes a copy (`try_clone`) of a stream made with
    /// `connect_timeout` for not connected, and does not shut it down.
    stream: Option<Arc<TcpStream>>,
    /// Bytes not sent yet.
    queued: usize,
    /// The node takes nothing for now, ...
    full: bool,
    /// ... or the core has not taken the last of it.
    unread: bool,
    /// The core wants no more of it.
    closed: bool,
}

impl Line {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state());
        self.changed.notify_all();
    }

    /// The core has taken the data of an event.
    pub(crate) fn taken(&self) {
        self.change(|s| s.unread = false);
    }

    /// Waits until more can be read; false: the link is closed.
    fn wait(&self) -> bool {
        let waits = |s: &mut State| (s.full || s.unread) && !s.closed;
        let s = self.changed.wait_while(self.state(), waits);
        !s.unwrap_or_else(|e| e.into_inner()).closed
    }
}

/// A link, as the core has it; dropped, it is broken off.
pub(super) struct TcpLink {
    line: Arc<Line>,
    /// None: it ends once everything is sent.
    out: Option<Sender<Vec<u8>>>,
}

impl TcpLink {
    /// Sets the link up; `tx` gets what becomes of it.
    pub(super) fn dial(address: String, tx: Sender<Input>) -> TcpLink {
        let line = Arc::new(Line::default());
        let (out, rx) = channel();
        let theirs = line.clone();
        let events = tx.clone();
        let thread = std::thread::Builder::new().name("node-tcp".into());
        let run = move || {
            run(&address, &theirs, rx, &events);
            let _ = events.send(Input::NodeTcp { line: theirs, event: TcpEvent::Down });
        };
        if thread.spawn(run).is_err() {
            let _ = tx.send(Input::NodeTcp { line: line.clone(), event: TcpEvent::Down });
        }
        TcpLink { line, out: Some(out) }
    }

    pub(super) fn is(&self, line: &Arc<Line>) -> bool {
        Arc::ptr_eq(&self.line, line)
    }

    pub(super) fn send(&self, data: Vec<u8>) {
        if let Some(out) = &self.out {
            self.line.state().queued += data.len();
            // (without the other end it is over anyway)
            let _ = out.send(data);
        }
    }

    /// The frames there is room for, now and while none waits.
    pub(super) fn free(&self) -> (usize, usize) {
        (QUEUE.saturating_sub(self.line.state().queued) / FRAME, QUEUE / FRAME)
    }

    /// The frames the node takes.
    pub(super) fn set_room(&self, frames: usize) {
        self.line.change(|s| s.full = frames == 0);
    }

    /// Ends the link once everything is sent.
    pub(super) fn finish(&mut self) {
        self.out = None;
    }
}

impl Drop for TcpLink {
    fn drop(&mut self) {
        self.line.change(|s| {
            s.closed = true;
            if let Some(stream) = s.stream.take() {
                shut_down(&stream);
            }
        });
    }
}

/// The link from its setup to its end.
fn run(address: &str, line: &Arc<Line>, out: Receiver<Vec<u8>>, tx: &Sender<Input>) {
    let Some(stream) = connect(address).map(Arc::new) else { return };
    {
        let mut s = line.state();
        if s.closed {
            return;
        }
        s.stream = Some(stream.clone());
    }
    let event = |event| tx.send(Input::NodeTcp { line: line.clone(), event }).is_ok();
    if !event(TcpEvent::Up) {
        return;
    }
    let (writer, theirs, wake) = (stream.clone(), line.clone(), tx.clone());
    let thread = std::thread::Builder::new().name("node-tcp-send".into());
    if thread.spawn(move || write(&writer, &theirs, &out, &wake)).is_err() {
        return;
    }
    let mut buffer = vec![0; CHUNK];
    while line.wait() {
        let n = match (&*stream).read(&mut buffer) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        line.state().unread = true;
        if !event(TcpEvent::Data(buffer[..n].to_vec())) {
            break;
        }
    }
    shut_down(&stream);
}

/// Ends the connection: first what goes out, so that the server reads an orderly end (Windows
/// breaks it off when both ways end at once while a thread reads).
fn shut_down(stream: &TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.shutdown(Shutdown::Read);
}

fn connect(address: &str) -> Option<TcpStream> {
    let all = address.to_socket_addrs().ok()?;
    all.into_iter().find_map(|a| TcpStream::connect_timeout(&a, CONNECT).ok())
}

fn write(mut stream: &TcpStream, line: &Line, out: &Receiver<Vec<u8>>, wake: &Sender<Input>) {
    while let Ok(data) = out.recv() {
        if stream.write_all(&data).is_err() {
            break;
        }
        line.state().queued -= data.len();
        // the node hears of the room
        let _ = wake.send(Input::Wake);
    }
    // (the other thread reads the end of it)
    shut_down(stream);
}
