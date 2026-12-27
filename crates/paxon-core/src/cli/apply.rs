//! The settings changed by the command line (`--edit`, `--setup-core`, `--setup-paxnet`) while no core runs
//! with them: a core that ends writes them.

use std::path::Path;

use config::Config;
use paxon_base::paths::system_config;
use paxon_link::lock;
use paxon_system::service::{self, Scope};

/// The service that runs with `settings`, if there is one for them.
pub(super) fn scope_of(settings: &Path) -> Option<Scope> {
    if settings == system_config() {
        Some(Scope::System)
    } else if Config::default_path().as_deref() == Some(settings) {
        Some(Scope::User)
    } else {
        None
    }
}

/// Whether [`apply`] can change `settings`, before anything is asked; `command` is what the
/// user has called.
pub(super) fn possible(settings: &Path, command: &str) -> Result<(), String> {
    let scope = scope_of(settings);
    if let Some(s) = scope {
        service::may_change(s, command)?;
    }
    // (the task of the user on Windows starts a core and leaves it alone)
    let stops = |s| service::active(s) && !(cfg!(windows) && s == Scope::User);
    if scope.is_some_and(stops) { Ok(()) } else { nobody_uses(settings) }
}

/// Err: a core that is no service runs with `settings`, perhaps for a window.
fn nobody_uses(settings: &Path) -> Result<(), String> {
    match lock::running(settings) {
        Some(core) => {
            Err(format!("a core runs with these settings (process {}): end it first", core.pid))
        }
        None => Ok(()),
    }
}

/// Runs `change` with the service of `settings` stopped, which is started again then, also if
/// it fails; whether there was one that ran.
pub(super) fn apply(
    settings: &Path,
    change: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    let scope = scope_of(settings);
    let stopped = match scope {
        Some(s) => service::stop(s)?,
        None => false,
    };
    let done = if stopped { change() } else { nobody_uses(settings).and_then(|()| change()) };
    let again = match scope {
        Some(s) if stopped => service::start(s),
        _ => Ok(()),
    };
    done.and(again).map(|()| stopped)
}
