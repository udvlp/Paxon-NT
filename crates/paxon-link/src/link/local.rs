//! The core of a settings file on this computer: found by its lock file, that of the system
//! service, or started (`paxon-core` next to the program), and ended.

use portable::time::{Duration, Instant};
use std::net::Shutdown;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use paxcore::Waker;
use paxon_base::version;
use proto::stream;

use super::remote::{CONNECT, ConnectError, Opened, RemoteLink, Target, open_at};
use crate::clients::LOCAL;
use crate::lock::{self, CoreInfo};
use crate::transport;

/// How long a core started here has to write its lock file, and how long the end of a core
/// is waited for.
const START: Duration = Duration::from_secs(15);
pub(super) const END: Duration = Duration::from_secs(30);

/// `paxon-core` next to this program, if it is there.
pub fn core_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "paxon-core.exe" } else { "paxon-core" };
    let p = exe.with_file_name(name);
    p.is_file().then_some(p)
}

/// The core of the settings file `settings`: the one running, else that of the system service
/// with the settings `service` if it runs and its lock file may be read, else one started now
/// from `program`; connected with the local key.
pub fn connect_local(
    program: &Path,
    settings: &Path,
    service: Option<&Path>,
    wake: Waker,
) -> Result<RemoteLink, ConnectError> {
    let target = Target::Local {
        program: program.to_path_buf(),
        settings: settings.to_path_buf(),
        service: service.map(Path::to_path_buf),
        on_service: Arc::default(),
    };
    RemoteLink::start(target, wake)
}

/// The settings of the system service's core that a window with the settings file `settings`
/// takes before it starts a core of its own (K-11): only a window with the user's default
/// settings does.
pub fn service_settings(settings: &Path) -> Option<PathBuf> {
    let service = paxon_base::paths::system_config();
    let default = config::Config::default_path()?;
    (settings == default && settings != service).then_some(service)
}

/// Connects to the core of `settings` on this computer: the one running if it fits, else that
/// of the system service with the settings `service`, else one started from `program`;
/// `on_service`: the link is on the service's core.
pub(super) fn open(
    program: &Path,
    settings: &Path,
    service: Option<&Path>,
    on_service: &AtomicBool,
) -> Result<Opened, ConnectError> {
    match lock::running(settings) {
        Some(info) => {
            let begun = Instant::now();
            // a newer core is not stopped by an older window: this program is the one to
            // be updated (CC-15); with its protocol it serves the window
            let newer = update::newer(&info.program, version::RELEASE).is_some();
            if info.program == version::RELEASE || newer {
                let tried = open_at(&info.address.to_string(), LOCAL, &info.key);
                if tried.is_ok() || newer {
                    return tried;
                }
            }
            // an older core (still running after an update) of the user's service is
            // restarted by it
            if paxon_system::service::restart_user_core(info.pid)
                && let Some(now) = lock::running(settings)
                && now.pid != info.pid
                && update::newer(version::RELEASE, &now.program).is_none()
            {
                return open_at(&now.address.to_string(), LOCAL, &now.key);
            }
            // another is stopped, one that is ending (no longer listening) waited for; then
            // one started
            let info = lock::running(settings).unwrap_or(info);
            let _ = pull_brake(&info);
            wait_ended(settings, begun);
            open_started(program, settings)
        }
        // the core of the system service, if it runs and this user may read its lock
        // file (K-11), before one of its own is started; once the window is on it, it waits
        // for it (its service manager starts it again) and starts no second core
        None => match service.map(|s| (s, lock::running(s))) {
            Some((_, Some(info))) => {
                on_service.store(true, Ordering::SeqCst);
                open_at(&info.address.to_string(), LOCAL, &info.key)
            }
            // (no second core beside it: devices and ports are the service's); a folder
            // this user may not look into is the service manager's to tell (every package
            // creates it, the service switched on or not)
            Some((s, None))
                if lock::hidden(s).unwrap_or_else(|| {
                    paxon_system::service::active(paxon_system::service::Scope::System)
                }) =>
            {
                Err(ConnectError::ServiceHidden { settings: s.to_path_buf() })
            }
            _ if on_service.load(Ordering::SeqCst) => Err(ConnectError::Other(format!(
                "the service core of {} is not running",
                service.unwrap_or(settings).display()
            ))),
            _ => open_started(program, settings),
        },
    }
}

/// Starts the core of `settings` ([`start_local`]) and connects to it. A core that ends right
/// after its lock file was there (the data folder taken: it holds the lock of its settings
/// first) is not reached: then why it did not start, as it wrote it.
fn open_started(program: &Path, settings: &Path) -> Result<Opened, ConnectError> {
    let info = start_local(program, settings)?;
    open_at(&info.address.to_string(), LOCAL, &info.key).map_err(|e| {
        // (written as it ends: a moment for it)
        let begun = Instant::now();
        loop {
            if let Some(failure) = crate::failed::take(settings) {
                break ConnectError::Start(failure);
            }
            if begun.elapsed() > Duration::from_secs(1) {
                break e;
            }
            thread::sleep(Duration::from_millis(50));
        }
    })
}

/// Starts `paxon-core` for `settings` (without a console window) and waits for its lock file;
/// ended before, why it did not start, as it wrote it (`failed`).
fn start_local(program: &Path, settings: &Path) -> Result<CoreInfo, ConnectError> {
    crate::failed::clear(settings);
    let mut p = paxon_base::quiet::command(program);
    p.arg("--config").arg(settings).arg("--with-clients");
    p.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = p.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let begun = Instant::now();
    let started = loop {
        if let Some(info) = lock::running(settings) {
            break Ok(info);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(crate::failed::take(settings).map_or_else(
                || ConnectError::Other(format!("{} ended ({status})", program.display())),
                ConnectError::Start,
            ));
        }
        if begun.elapsed() > START {
            break Err(ConnectError::Other(format!("{} did not start", program.display())));
        }
        thread::sleep(Duration::from_millis(50));
    };
    // waited for when it ends: no zombie on Unix for each core the window starts (CC-40)
    let _ = thread::Builder::new().name("core process".into()).spawn(move || child.wait());
    started
}

/// Asks the local core of `info` to stop, whatever version it is (the emergency brake); its
/// links are kept.
pub fn pull_brake(info: &CoreInfo) -> Result<(), String> {
    let t = transport::dial(&info.address.to_string(), CONNECT, CONNECT, CONNECT)?;
    let stopped = stream::stop(t.reader, t.writer, &info.key).map_err(|e| e.to_string());
    t.closer.shutdown(Shutdown::Both);
    stopped
}

/// Ends the core of `settings` if it runs (its links kept) and waits until it has ended: the
/// window's own core gives way to a service being set up (K-8).
pub fn end_core(settings: &Path) -> Result<(), String> {
    let Some(info) = lock::running(settings) else { return Ok(()) };
    let begun = Instant::now();
    pull_brake(&info)?;
    wait_ended(settings, begun);
    match lock::running(settings) {
        Some(_) => Err(format!("the core of {} does not end", settings.display())),
        None => Ok(()),
    }
}

/// Waits until the core of `settings` has ended (its lock file is gone), at most [`END`] from
/// `begun`.
pub(super) fn wait_ended(settings: &Path, begun: Instant) {
    while lock::running(settings).is_some() && begun.elapsed() < END {
        thread::sleep(Duration::from_millis(50));
    }
}
