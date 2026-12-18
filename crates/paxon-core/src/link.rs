//! The client's side of a core in a process of its own: [`RemoteLink`], a
//! [`CoreLink`] over TCP ([`proto`]), and [`connect_local`], which finds the core of a settings
//! file by its lock file or starts it (`paxon-core` next to the program) and connects with the
//! local key. A connection lost without the core's end is made again: the link tries every few
//! seconds (a local core that is gone is started again) and counts the connections
//! ([`LinkState::generation`]); the client then asks for the state again.

use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, CoreLink, Event, LinkState, Waker};
use proto::stream::{self, Receiver, Sender};
use proto::{Hello, Key, Role, ToClient, ToCore};

use crate::clients::LOCAL;
use crate::lock::{self, CoreInfo};
use crate::server::HEARTBEAT;
use crate::version;

/// How long a core started here has to write its lock file, and how long the end of a core
/// is waited for.
const START: Duration = Duration::from_secs(15);
const END: Duration = Duration::from_secs(30);
/// The waits between the tries to connect again: longer each time, up to the last.
const AGAIN: [Duration; 4] = [
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];

/// The core connected to.
#[derive(Clone)]
enum Target {
    /// The core of a settings file on this computer, started from `program` if it is not
    /// running.
    Local {
        program: PathBuf,
        settings: PathBuf,
    },
    Remote {
        address: String,
        name: String,
        key: Key,
    },
}

/// The events come, the state of the connection.
struct Inbox {
    events: Vec<Event>,
    state: LinkState,
    /// The core has said it ends, or it was told to: its going is no loss, it is not
    /// connected to again.
    ending: bool,
    /// The connection has ended for good (ending, or the link dropped).
    closed: bool,
}

/// The connection being used: its sender and the socket (shut down to end the reader).
struct Conn {
    sender: Sender<TcpStream>,
    stream: TcpStream,
}

struct Shared {
    inbox: Mutex<Inbox>,
    changed: Condvar,
    conn: Mutex<Option<Conn>>,
    /// The link has been dropped: the threads end.
    done: AtomicBool,
    target: Target,
    wake: Waker,
}

impl Shared {
    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn conn(&self) -> MutexGuard<'_, Option<Conn>> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn quit(&self) -> bool {
        self.done.load(Ordering::SeqCst) || self.inbox().ending
    }

    /// Something has changed: the waiting are told, the window woken.
    fn notify(&self, inbox: MutexGuard<'_, Inbox>) {
        self.changed.notify_all();
        drop(inbox);
        (self.wake)();
    }
}

/// A core in another process, over TCP.
pub struct RemoteLink {
    shared: Arc<Shared>,
}

/// This client's [`Hello`].
fn hello() -> Hello {
    let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME"));
    Hello { program: version::RELEASE.into(), name: name.unwrap_or_default(), knows: vec![] }
}

/// Connects to `target`: its address, the connection and the stream it reads from.
fn open(target: &Target) -> Result<(String, Conn, Receiver<TcpStream>), String> {
    let (address, name, key) = match target {
        Target::Local { program, settings } => {
            let info = match lock::running(settings) {
                Some(info) => info,
                None => start_local(program, settings)?,
            };
            (info.address.to_string(), LOCAL.to_string(), info.key)
        }
        Target::Remote { address, name, key } => (address.clone(), name.clone(), key.clone()),
    };
    let stream = TcpStream::connect(&address).map_err(|e| format!("{address}: {e}"))?;
    let _ = stream.set_nodelay(true);
    let reader = stream.try_clone().map_err(|e| e.to_string())?;
    let writer = stream.try_clone().map_err(|e| e.to_string())?;
    let c = stream::connect(reader, writer, Role::Desktop, (&name, &key), &hello())
        .map_err(|e| format!("{address}: {e}"))?;
    Ok((address, Conn { sender: c.sender, stream }, c.receiver))
}

impl RemoteLink {
    /// Connects to the core at `address` with the key named `name`; `wake` is called whenever
    /// events have come or the connection has changed (from the link's threads).
    pub fn connect(address: &str, key: (&str, &Key), wake: Waker) -> Result<RemoteLink, String> {
        let (name, key) = (key.0.to_string(), key.1.clone());
        RemoteLink::start(Target::Remote { address: address.to_string(), name, key }, wake)
    }

    fn start(target: Target, wake: Waker) -> Result<RemoteLink, String> {
        let (address, conn, receiver) = open(&target)?;
        let local = matches!(target, Target::Local { .. });
        let state = LinkState { address, local, connected: true, generation: 0 };
        let shared = Arc::new(Shared {
            inbox: Mutex::new(Inbox { events: Vec::new(), state, ending: false, closed: false }),
            changed: Condvar::new(),
            conn: Mutex::new(Some(conn)),
            done: AtomicBool::new(false),
            target,
            wake,
        });
        {
            let shared = shared.clone();
            thread::spawn(move || read(&shared, receiver));
        }
        {
            let shared = shared.clone();
            thread::spawn(move || heartbeat(&shared));
        }
        Ok(RemoteLink { shared })
    }

    /// Whether the core is connected now.
    pub fn connected(&self) -> bool {
        self.shared.inbox().state.connected
    }

    /// Whether the connection has ended for good (the core has ended).
    pub fn closed(&self) -> bool {
        self.shared.inbox().closed
    }
}

/// Reads the events of the connection; when it breaks without the core's end, connects again.
fn read(shared: &Shared, mut receiver: Receiver<TcpStream>) {
    loop {
        loop {
            let m = receiver.receive::<ToClient<Event>>();
            let mut i = shared.inbox();
            match m {
                Ok(ToClient::Event { event, .. }) => {
                    i.ending |= matches!(event, Event::Stopped);
                    i.events.push(event);
                    shared.notify(i);
                }
                Ok(ToClient::Heartbeat | ToClient::Unknown) => {}
                Err(_) => {
                    i.state.connected = false;
                    i.closed = i.ending;
                    shared.notify(i);
                    break;
                }
            }
        }
        *shared.conn() = None;
        // again, after a pause that grows
        let mut tries = 0;
        receiver = loop {
            let pause = AGAIN[tries.min(AGAIN.len() - 1)];
            let begun = Instant::now();
            while begun.elapsed() < pause {
                if shared.quit() {
                    let mut i = shared.inbox();
                    i.closed = true;
                    shared.notify(i);
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            tries += 1;
            if let Ok((address, conn, receiver)) = open(&shared.target) {
                *shared.conn() = Some(conn);
                let mut i = shared.inbox();
                i.state.address = address;
                i.state.connected = true;
                i.state.generation = i.state.generation.wrapping_add(1);
                shared.notify(i);
                break receiver;
            }
        };
    }
}

/// A heartbeat every [`HEARTBEAT`], whatever else goes.
fn heartbeat(shared: &Shared) {
    loop {
        let begun = Instant::now();
        while begun.elapsed() < HEARTBEAT {
            if shared.done.load(Ordering::SeqCst) {
                return;
            }
            thread::sleep(Duration::from_millis(250));
        }
        if let Some(c) = shared.conn().as_mut() {
            let _ = c.sender.send(&ToCore::<Command>::Heartbeat);
        }
    }
}

impl CoreLink for RemoteLink {
    fn send(&self, command: Command) -> bool {
        match self.shared.conn().as_mut() {
            Some(c) => c.sender.send(&ToCore::Command { command }).is_ok(),
            None => false,
        }
    }

    fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut self.shared.inbox().events)
    }

    /// Tells the core to end and waits for its last events; a local core also until it has
    /// written its settings (its lock file is gone).
    fn shutdown(self: Box<Self>, keep_links: bool) -> Vec<Event> {
        self.shared.inbox().ending = true;
        self.send(Command::Shutdown { keep_links });
        let begun = Instant::now();
        let mut events = Vec::new();
        {
            let mut i = self.shared.inbox();
            loop {
                let stopped = i.events.iter().any(|e| matches!(e, Event::Stopped));
                events.append(&mut i.events);
                if stopped || !i.state.connected || begun.elapsed() > END {
                    break;
                }
                i = self
                    .shared
                    .changed
                    .wait_timeout(i, Duration::from_millis(200))
                    .map(|r| r.0)
                    .unwrap_or_else(|e| e.into_inner().0);
            }
        }
        if let Target::Local { settings, .. } = &self.shared.target {
            while lock::running(settings).is_some() && begun.elapsed() < END {
                thread::sleep(Duration::from_millis(50));
            }
        }
        if !events.iter().any(|e| matches!(e, Event::Stopped)) {
            events.push(Event::Stopped);
        }
        events
    }

    fn separate(&self) -> bool {
        true
    }

    fn link_state(&self) -> Option<LinkState> {
        Some(self.shared.inbox().state.clone())
    }
}

impl Drop for RemoteLink {
    fn drop(&mut self) {
        self.shared.done.store(true, Ordering::SeqCst);
        if let Some(c) = self.shared.conn().as_ref() {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
    }
}

/// `paxon-core` next to this program, if it is there.
pub fn core_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "paxon-core.exe" } else { "paxon-core" };
    let p = exe.with_file_name(name);
    p.is_file().then_some(p)
}

/// The core of the settings file `settings`: the one running, or one started now from
/// `program`; connected with the local key.
pub fn connect_local(program: &Path, settings: &Path, wake: Waker) -> Result<RemoteLink, String> {
    let target = Target::Local { program: program.to_path_buf(), settings: settings.to_path_buf() };
    RemoteLink::start(target, wake)
}

/// Starts `paxon-core` for `settings` (without a console window) and waits for its lock file.
fn start_local(program: &Path, settings: &Path) -> Result<CoreInfo, String> {
    let mut p = std::process::Command::new(program);
    p.arg("--config").arg(settings);
    p.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        p.creation_flags(0x0800_0000);
    }
    let mut child = p.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let begun = Instant::now();
    loop {
        if let Some(info) = lock::running(settings) {
            return Ok(info);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("{} ended ({status})", program.display()));
        }
        if begun.elapsed() > START {
            return Err(format!("{} did not start", program.display()));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
