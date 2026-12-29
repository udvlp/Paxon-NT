//! The systemd units: those of the package (`/usr/lib/systemd`) when they fit, else units
//! of their own in `/etc/systemd/system` or `~/.config/systemd/user`.

use super::*;

const PACKAGED_SYSTEM: &str = "/usr/lib/systemd/system/paxon-core.service";
const PACKAGED_USER: &str = "/usr/lib/systemd/user/paxon-core.service";
const PACKAGED_SYSUSERS: &str = "/usr/lib/sysusers.d/paxon.conf";
const PACKAGED_TMPFILES: &str = "/usr/lib/tmpfiles.d/paxon.conf";
const OWN_SYSTEM: &str = "/etc/systemd/system/paxon-core.service";
const OWN_SYSUSERS: &str = "/etc/sysusers.d/paxon.conf";
const OWN_TMPFILES: &str = "/etc/tmpfiles.d/paxon.conf";

fn own_unit(scope: Scope) -> Result<PathBuf, String> {
    match scope {
        Scope::System => Ok(PathBuf::from(OWN_SYSTEM)),
        Scope::User => dirs::config_dir()
            .map(|d| d.join("systemd/user").join(UNIT))
            .ok_or_else(|| "no folder for the user's units".to_string()),
    }
}

pub fn installed(scope: Scope) -> bool {
    systemctl(scope, &["is-enabled", "--quiet", UNIT]).is_ok()
}

pub fn active(scope: Scope) -> bool {
    systemctl(scope, &["is-active", "--quiet", UNIT]).is_ok()
}

/// Stops the unit unless it is inactive already (a failed one is waiting for its next try).
pub fn stop(scope: Scope) -> Result<bool, String> {
    let state = systemctl(scope, &["show", "--property=ActiveState", "--value", UNIT])?;
    if state.trim() == "inactive" {
        return Ok(false);
    }
    systemctl(scope, &["stop", UNIT]).map(|_| true)
}

pub fn start(scope: Scope) -> Result<(), String> {
    // (several changes in a row count as starting too often)
    let _ = systemctl(scope, &["reset-failed", UNIT]);
    systemctl(scope, &["start", UNIT]).map(|_| ())
}

pub fn restart_user_core(pid: u32) -> bool {
    let main = systemctl(Scope::User, &["show", "--property=MainPID", "--value", UNIT]);
    if !main.is_ok_and(|p| p.trim().parse() == Ok(pid)) {
        return false;
    }
    // (the packages have replaced the unit too)
    let _ = systemctl(Scope::User, &["daemon-reload"]);
    match systemctl(Scope::User, &["restart", UNIT]) {
        Ok(_) => true,
        Err(e) => {
            paxon_base::log::error(&e);
            false
        }
    }
}

fn systemctl(scope: Scope, args: &[&str]) -> Result<String, String> {
    let mut all = Vec::new();
    if scope == Scope::User {
        all.push("--user");
    }
    all.extend_from_slice(args);
    command("systemctl", &all)
}

fn is_root() -> bool {
    // SAFETY: no arguments, no state
    unsafe { libc::geteuid() == 0 }
}

pub fn manage(what: Manage, setup: &Setup) -> Result<String, String> {
    let scope = setup.scope;
    if scope == Scope::System && what != Manage::Status && !is_root() {
        return Err(format!(
            "the system service needs root: sudo {} {} --system",
            setup.program.display(),
            if what == Manage::Install { "--install-service" } else { "--uninstall-service" }
        ));
    }
    match what {
        Manage::Install => install(setup),
        Manage::Uninstall => {
            let mut said = String::new();
            if let Err(e) = systemctl(scope, &["disable", "--now", UNIT]) {
                said += &format!("{e}\n");
            }
            if remove_written(&own_unit(scope)?)? {
                said += "unit removed\n";
            }
            systemctl(scope, &["daemon-reload"])?;
            Ok(said + &format!("the {} service is off", scope.word()))
        }
        Manage::Status => {
            // `status` fails for a service that is not running: its text is the answer
            Ok(systemctl(scope, &["status", "--no-pager", UNIT]).unwrap_or_else(|e| e))
        }
    }
}

fn install(setup: &Setup) -> Result<String, String> {
    let scope = setup.scope;
    let appimage = std::env::var_os("APPIMAGE").is_some();
    can_run(scope, appimage)?;
    if scope == Scope::System {
        can_take_data()?;
    }
    let mut said = String::new();
    if appimage {
        said += &format!(
            "note: the service runs the AppImage {}; moved or removed, the service fails\n",
            setup.program.display()
        );
    }
    let packaged = if scope == Scope::System { PACKAGED_SYSTEM } else { PACKAGED_USER };
    let default =
        Setup { scope, program: PathBuf::from(LINUX_PROGRAM), config: None, listen: None };
    let own = own_unit(scope)?;
    if *setup == default && Path::new(packaged).is_file() {
        remove_written(&own)?;
    } else {
        write_file(&own, &setup.systemd_unit(true))?;
        said += &format!("unit {}\n", own.display());
    }
    if scope == Scope::System {
        if !Path::new(PACKAGED_SYSUSERS).is_file() {
            write_file(Path::new(OWN_SYSUSERS), &sysusers(true))?;
        }
        if !Path::new(PACKAGED_TMPFILES).is_file() {
            write_file(Path::new(OWN_TMPFILES), &tmpfiles(true))?;
        }
        command("systemd-sysusers", &[])?;
        command("systemd-tmpfiles", &["--create", "paxon.conf"])?;
        let ran = replaces_data() && stop(scope)?;
        said += &take_data(Some(LINUX_ACCOUNT)).inspect_err(|_| {
            if ran {
                let _ = start(scope);
            }
        })?;
        // the windows of the group's members take the service's core (K-11)
        said += &match installing_user() {
            Some(u) if command("usermod", &["-aG", LINUX_ACCOUNT, &u]).is_ok() => {
                format!("{u} is in the group {LINUX_ACCOUNT}: {}\n", group_note())
            }
            _ => format!("{}\n", group_note()),
        };
    }
    systemctl(scope, &["daemon-reload"])?;
    systemctl(scope, &["enable", UNIT])?;
    // (one that runs already is to run with the program and the options of now; `enable --now`
    // would leave it as it is)
    let _ = systemctl(scope, &["reset-failed", UNIT]);
    systemctl(scope, &["restart", UNIT])?;
    said += &format!("the {} service runs ({UNIT})", scope.word());
    if scope == Scope::User {
        said += "\nto run it without a login as well: loginctl enable-linger";
    } else {
        said += &format!("\nits settings: {}", system_config().display());
    }
    Ok(said)
}
