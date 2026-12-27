//! `--self-update`: the newest release installed by the core that runs, asked as a window on
//! another computer asks it ([`paxon_system::upgrade`]). As a service of the system it has a
//! helper with the rights to install, so whoever may ask the core needs none of their own. Where
//! no core runs, or it has no way, the program installs the release itself if it can.

use std::path::Path;
use std::time::{Duration, Instant};

use paxon_link::link::request_local_update;
use paxon_link::lock::{self, CoreInfo};
use paxon_system::upgrade::{self, Helper};
use proto::upgrade::{Answer, Reason};

use super::running::{self, NoCore};

/// How long the core may take to come back in the new version: it downloads some 50 MB.
const LIMIT: Duration = Duration::from_secs(15 * 60);
/// How often it is looked at.
const STEP: Duration = Duration::from_secs(1);

pub(super) fn run(settings: &Path, or_service: bool) -> Result<(), String> {
    let tag = update::fetch_latest().map_err(|e| format!("the newest release: {e}"))?;
    match running::find(settings, or_service) {
        Ok((settings, core)) => match update::newer(&tag, &core.program) {
            Some(version) => by_core(&settings, &core, &version),
            None => {
                println!("the core runs Paxon NT {}, the newest release", core.program);
                Ok(())
            }
        },
        Err(NoCore::Absent(_)) => match update::newer(&tag, &update::current_version()) {
            Some(version) => here(&version),
            None => {
                println!("Paxon NT {} is the newest release", update::current_version());
                Ok(())
            }
        },
        Err(hidden) => Err(hidden.into()),
    }
}

/// Installs `version` without a core.
fn here(version: &str) -> Result<(), String> {
    let said = upgrade::install_here(version)?;
    if !said.is_empty() {
        println!("{said}");
    }
    Ok(())
}

/// Has `core`, that of `settings`, install `version` and waits until it is back.
fn by_core(settings: &Path, core: &CoreInfo, version: &str) -> Result<(), String> {
    let helper = Helper::now();
    let (answer, reason) = request_local_update(core, version).map_err(|e| e.to_string())?;
    match answer {
        Answer::Started => {}
        Answer::NotNewer => {
            println!("{reason}");
            return Ok(());
        }
        Answer::Failed => return Err(format!("Paxon NT {version} not installed: {reason}")),
        Answer::NoWay => return no_way(core, version, &reason),
    }
    println!("the core updates itself from Paxon NT {} to {version}", core.program);
    // (the setup cannot replace this program while it runs)
    if cfg!(windows) {
        println!("paxon-core --status tells when it is done");
        return Ok(());
    }
    let program = || lock::running(settings).map(|c| c.program);
    wait(version, program, || helper.failed(), LIMIT, STEP)?;
    println!("done: the core runs Paxon NT {version}");
    Ok(())
}

/// The core cannot install `version` where it runs, for `reason`: this program does if it can.
fn no_way(core: &CoreInfo, version: &str, reason: &str) -> Result<(), String> {
    match Reason::of(reason) {
        // (the setup would wait in vain for the end of the core)
        Some(Reason::ByHand) if cfg!(windows) && update::install().is_some() => {
            Err(format!("Paxon NT {version} is there; Paxon installs it: Help › Check for Updates"))
        }
        Some(Reason::ByHand | Reason::PackagesOnlyAsService) => {
            here(version)?;
            println!("the core goes on as Paxon NT {} until it is started again", core.program);
            Ok(())
        }
        _ => Err(reason.to_string()),
    }
}

/// Waits until the core that `program` tells the version of runs `version` or a newer one, at
/// most `limit`; `failed` tells that the helper gave up.
fn wait(
    version: &str,
    program: impl Fn() -> Option<String>,
    failed: impl Fn() -> bool,
    limit: Duration,
    step: Duration,
) -> Result<(), String> {
    let start = Instant::now();
    loop {
        // (none while it restarts)
        if program().is_some_and(|p| update::newer(version, &p).is_none()) {
            return Ok(());
        }
        if failed() {
            return Err(format!(
                "Paxon NT {version} not installed; why: sudo journalctl -u paxon-core-update"
            ));
        }
        if start.elapsed() >= limit {
            return Err(format!(
                "the core does not run Paxon NT {version} yet; its log paxon-core.log tells more"
            ));
        }
        std::thread::sleep(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const SOON: Duration = Duration::from_millis(1);

    /// The core goes on for a while, is away while it restarts and comes back in the new
    /// version.
    #[test]
    fn it_waits_for_the_new_version() {
        let looks = Cell::new(0);
        let program = || {
            looks.set(looks.get() + 1);
            match looks.get() {
                1 | 2 => Some("4.0.4060".to_string()),
                3 => None,
                _ => Some("4.0.4061".to_string()),
            }
        };
        assert_eq!(wait("4.0.4061", program, || false, LIMIT, SOON), Ok(()));
        assert_eq!(looks.get(), 4);
    }

    #[test]
    fn a_failed_helper_and_the_limit_end_the_wait() {
        let old = || Some("4.0.4060".to_string());
        let e = wait("4.0.4061", old, || true, LIMIT, SOON).unwrap_err();
        assert!(e.contains("journalctl"), "{e}");
        let e = wait("4.0.4061", old, || false, Duration::ZERO, SOON).unwrap_err();
        assert!(e.contains("paxon-core.log"), "{e}");
    }
}
