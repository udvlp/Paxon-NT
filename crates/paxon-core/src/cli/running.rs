//! The core that runs on this computer, asked by the commands of the command line (`--status`,
//! `--node`, `--self-update`). They never start one.

use std::path::{Path, PathBuf};

use paxcore::Waker;
use paxon_base::paths::system_config;
use paxon_link::link::RemoteLink;
use paxon_link::lock::{self, CoreInfo};
use paxon_system::service::{self, Scope};

/// Why there is no core to ask.
#[derive(Debug)]
pub(super) enum NoCore {
    /// One runs, but this user has no right to ask it.
    Hidden(String),
    /// None runs.
    Absent(String),
}

impl From<NoCore> for String {
    fn from(n: NoCore) -> String {
        match n {
            NoCore::Hidden(e) | NoCore::Absent(e) => e,
        }
    }
}

/// The settings file of the core that runs and the core: that of `settings`, else with
/// `or_service` that of the system service, as a window takes it.
pub(super) fn find(settings: &Path, or_service: bool) -> Result<(PathBuf, CoreInfo), NoCore> {
    let service = system_config();
    let mut asked = vec![settings.to_path_buf()];
    if or_service && settings != service {
        asked.push(service.clone());
    }
    for s in &asked {
        if let Some(info) = lock::running(s) {
            return Ok((s.clone(), info));
        }
    }
    // (the folder of the service lets only its group in)
    let hidden = |s: &PathBuf| {
        lock::hidden(s).unwrap_or_else(|| *s == service && service::active(Scope::System))
    };
    Err(match asked.iter().find(|s| hidden(s)) {
        Some(s) => NoCore::Hidden(format!(
            "you have no right to ask the core of {}: {WHO_MAY}",
            s.display()
        )),
        None => {
            // (without settings of the user the service's are meant)
            let services = or_service && !settings.exists() && service::installed(Scope::System);
            let meant = if services { service.as_path() } else { settings };
            NoCore::Absent(format!("no core runs for {}", meant.display()))
        }
    })
}

const WHO_MAY: &str = if cfg!(windows) {
    "take a console with administrator rights"
} else {
    "use sudo, or be a member of its group (after logging in again)"
};

/// Connects to the core that [`find`] finds.
pub(super) fn connect(
    settings: &Path,
    or_service: bool,
    wake: Waker,
) -> Result<(PathBuf, RemoteLink), String> {
    let (settings, info) = find(settings, or_service)?;
    let link = RemoteLink::connect_tool(&info, wake).map_err(|e| e.to_string())?;
    Ok((settings, link))
}
