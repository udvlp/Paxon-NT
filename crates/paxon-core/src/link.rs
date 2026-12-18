//! The client's side of a core in a process of its own: [`RemoteLink`], a
//! [`CoreLink`] over TCP ([`proto`]), and [`connect_local`], which finds the core of a settings
//! file by its lock file or starts it (`paxon-core` next to the program) and connects with the
//! local key.

use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, CoreLink, Event, Waker};
use proto::stream::{self, Sender};
use proto::{Hello, Key, Role, ToClient, ToCore};

use crate::clients::LOCAL;
use crate::lock::{self, CoreInfo};
use crate::server::HEARTBEAT;
use crate::version;

/// How long a core started here has to write its lock file, and how long the end of a core
/// is waited for.
const START: Duration = Duration::from_secs(15);
const END: Duration = Duration::from_secs(30);

/// The events come and the end of the connection.
#[derive(Default)]
struct Inbox {
    events: Vec<Event>,
    /// The connection has ended (the core has stopped or is gone).
    closed: bool,
    /// The core has said it ends, or it was told to: its going is no loss.
    ending: bool,
}

/// A core in another process, over TCP.
pub struct RemoteLink {
    sender: Arc<Mutex<Sender<TcpStream>>>,
    inbox: Arc<(Mutex<Inbox>, Condvar)>,
    stream: TcpStream,
    /// Ends the heartbeat.
    done: Arc<AtomicBool>,
    /// The settings file of a local core: its end is awaited by its lock file.
    settings: Option<PathBuf>,
}

/// This client's [`Hello`].
fn hello() -> Hello {
    let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME"));
    Hello { program: version::RELEASE.into(), name: name.unwrap_or_default(), knows: vec![] }
}

impl RemoteLink {
    /// Connects to the core at `address` with the key `key_name`; `wake` is called whenever
    /// events have come (from the reader's thread).
    pub fn connect(address: &str, key: (&str, &Key), wake: Waker) -> Result<RemoteLink, String> {
        let stream = TcpStream::connect(address).map_err(|e| format!("{address}: {e}"))?;
        let _ = stream.set_nodelay(true);
        let reader = stream.try_clone().map_err(|e| e.to_string())?;
        let writer = stream.try_clone().map_err(|e| e.to_string())?;
        let c = stream::connect(reader, writer, Role::Desktop, key, &hello())
            .map_err(|e| format!("{address}: {e}"))?;
        let inbox = Arc::new((Mutex::new(Inbox::default()), Condvar::new()));
        let sender = Arc::new(Mutex::new(c.sender));
        let done = Arc::new(AtomicBool::new(false));
        {
            let (inbox, mut receiver) = (inbox.clone(), c.receiver);
            thread::spawn(move || {
                loop {
                    let m = receiver.receive::<ToClient<Event>>();
                    let (lock, cv) = &*inbox;
                    let mut i = lock.lock().unwrap_or_else(|e| e.into_inner());
                    match m {
                        Ok(ToClient::Event { event, .. }) => {
                            i.ending |= matches!(event, Event::Stopped);
                            i.events.push(event);
                        }
                        Ok(ToClient::Heartbeat | ToClient::Unknown) => continue,
                        Err(_) => {
                            i.closed = true;
                            if !i.ending {
                                let text = i18n::tr!(i18n::main::CORE_CONNECTION_LOST).to_string();
                                i.events.push(Event::Message { text });
                            }
                            cv.notify_all();
                            drop(i);
                            wake();
                            break;
                        }
                    }
                    cv.notify_all();
                    drop(i);
                    wake();
                }
            });
        }
        {
            let (sender, done) = (sender.clone(), done.clone());
            // a heartbeat every HEARTBEAT, whatever else goes
            thread::spawn(move || {
                let tick = Duration::from_millis(250);
                loop {
                    let begun = Instant::now();
                    while begun.elapsed() < HEARTBEAT {
                        if done.load(Ordering::SeqCst) {
                            return;
                        }
                        thread::sleep(tick);
                    }
                    let mut s = sender.lock().unwrap_or_else(|e| e.into_inner());
                    if s.send(&ToCore::<Command>::Heartbeat).is_err() {
                        return;
                    }
                }
            });
        }
        Ok(RemoteLink { sender, inbox, stream, done, settings: None })
    }

    /// Whether the connection has ended.
    pub fn closed(&self) -> bool {
        self.inbox.0.lock().unwrap_or_else(|e| e.into_inner()).closed
    }
}

impl CoreLink for RemoteLink {
    fn send(&self, command: Command) -> bool {
        let mut s = self.sender.lock().unwrap_or_else(|e| e.into_inner());
        s.send(&ToCore::Command { command }).is_ok()
    }

    fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut self.inbox.0.lock().unwrap_or_else(|e| e.into_inner()).events)
    }

    /// Tells the core to end and waits for its last events; a local core also until it has
    /// written its settings (its lock file is gone).
    fn shutdown(self: Box<Self>, keep_links: bool) -> Vec<Event> {
        self.inbox.0.lock().unwrap_or_else(|e| e.into_inner()).ending = true;
        self.send(Command::Shutdown { keep_links });
        let begun = Instant::now();
        let (lock, cv) = &*self.inbox;
        let mut events = Vec::new();
        {
            let mut i = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let stopped = i.events.iter().any(|e| matches!(e, Event::Stopped));
                events.append(&mut i.events);
                if stopped || i.closed || begun.elapsed() > END {
                    break;
                }
                i = cv
                    .wait_timeout(i, Duration::from_millis(200))
                    .map(|r| r.0)
                    .unwrap_or_else(|e| e.into_inner().0);
            }
        }
        if let Some(s) = &self.settings {
            while lock::running(s).is_some() && begun.elapsed() < END {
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
}

impl Drop for RemoteLink {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
        let _ = self.stream.shutdown(Shutdown::Both);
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
    let info = match lock::running(settings) {
        Some(info) => info,
        None => start_local(program, settings)?,
    };
    let mut link = RemoteLink::connect(&info.address.to_string(), (LOCAL, &info.key), wake)?;
    link.settings = Some(settings.to_path_buf());
    Ok(link)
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
