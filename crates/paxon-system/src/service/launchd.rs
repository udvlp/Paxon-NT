//! launchd: a LaunchAgent in `~/Library/LaunchAgents` (domain `gui/<uid>`) or a
//! LaunchDaemon in `/Library/LaunchDaemons` (domain `system`) under the account `_paxon`.

use std::time::{Duration, Instant};

use super::*;

fn domain(scope: Scope) -> String {
    match scope {
        // SAFETY: no arguments, no state
        Scope::User => format!("gui/{}", unsafe { libc::getuid() }),
        Scope::System => "system".into(),
    }
}

/// Has launchd let go of the service, and waits until its core has ended.
fn let_go(scope: Scope) {
    let _ = command("launchctl", &["bootout", &format!("{}/{LAUNCHD_LABEL}", domain(scope))]);
    // (it may return while the core still ends; until then bootstrap fails)
    let begun = Instant::now();
    while runs(scope) && begun.elapsed() < Duration::from_secs(u64::from(STOP_SECS) + 5) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn plist_path(scope: Scope) -> Result<PathBuf, String> {
    let name = format!("{LAUNCHD_LABEL}.plist");
    match scope {
        Scope::User => dirs::home_dir()
            .map(|h| h.join("Library/LaunchAgents").join(name))
            .ok_or_else(|| "no home folder".to_string()),
        Scope::System => Ok(Path::new("/Library/LaunchDaemons").join(name)),
    }
}

pub fn manage(what: Manage, setup: &Setup) -> Result<String, String> {
    let scope = setup.scope;
    // SAFETY: no arguments, no state
    if scope == Scope::System && what != Manage::Status && unsafe { libc::geteuid() } != 0 {
        return Err("the system service needs root (sudo)".into());
    }
    let service = format!("{}/{LAUNCHD_LABEL}", domain(scope));
    let plist = plist_path(scope)?;
    // the LaunchAgent of the app, through SMAppService (K-3): in Login Items, where the user
    // sees and may switch it off
    let app = (scope == Scope::User).then(|| login_item(setup)).flatten();
    match what {
        Manage::Install if app.is_some() => {
            // one set up before with launchctl gives way
            let _ = command("launchctl", &["bootout", &service]);
            remove_written(&plist)?;
            login_items::register()
        }
        Manage::Install => {
            let mut said = String::new();
            if scope == Scope::System {
                can_take_data()?;
                account()?;
                let data = Path::new(MAC_DATA);
                std::fs::create_dir_all(data).map_err(|e| format!("{MAC_DATA}: {e}"))?;
                command("chown", &[&format!("{MAC_ACCOUNT}:{MAC_ACCOUNT}"), MAC_DATA])?;
                command("chmod", &["750", MAC_DATA])?;
                let ran = replaces_data() && runs(scope);
                if ran {
                    let_go(scope);
                }
                said += &take_data(Some(MAC_ACCOUNT)).inspect_err(|_| {
                    if ran {
                        let p = plist.to_string_lossy();
                        let _ = command("launchctl", &["bootstrap", &domain(scope), &p]);
                    }
                })?;
                said += "note: a LaunchDaemon gets no microphone, so no soundmodem\n";
                // the windows of the group's members take the service's core (K-11)
                let added = installing_user().filter(|u| {
                    let edit = ["-o", "edit", "-a", u.as_str(), "-t", "user", MAC_ACCOUNT];
                    command("dseditgroup", &edit).is_ok()
                });
                said += &match added {
                    Some(u) => format!("{u} is in the group {MAC_ACCOUNT}: {}\n", group_note()),
                    None => format!("{}\n", group_note()),
                };
            }
            write_file(&plist, &setup.launchd_plist(false, true))?;
            let_go(scope);
            let p = plist.to_string_lossy();
            command("launchctl", &["bootstrap", &domain(scope), &p])?;
            Ok(said + &format!("the {} service runs ({})", scope.word(), plist.display()))
        }
        Manage::Uninstall => {
            if scope == Scope::User && login_items::available() {
                login_items::unregister()?;
            }
            let _ = command("launchctl", &["bootout", &service]);
            remove_written(&plist)?;
            Ok(format!("the {} service is off", scope.word()))
        }
        Manage::Status => {
            let item = (scope == Scope::User && login_items::available())
                .then(login_items::status)
                .map(|s| format!("Login Items: {s}\n"))
                .unwrap_or_default();
            Ok(item
                + &command("launchctl", &["print", &service])
                    .unwrap_or_else(|_| format!("no {} service {LAUNCHD_LABEL}", scope.word())))
        }
    }
}

/// Whether launchd has the service.
pub fn runs(scope: Scope) -> bool {
    command("launchctl", &["print", &format!("{}/{LAUNCHD_LABEL}", domain(scope))]).is_ok()
}

/// Starts the service anew, ending the core that runs (its plist keeps it running, so it
/// cannot just be stopped before).
pub fn start(scope: Scope) -> Result<(), String> {
    let service = format!("{}/{LAUNCHD_LABEL}", domain(scope));
    command("launchctl", &["kickstart", "-k", &service]).map(|_| ())
}

pub fn installed(scope: Scope) -> bool {
    let item = scope == Scope::User
        && login_items::available()
        && matches!(login_items::status(), "enabled" | "waiting to be allowed");
    item || plist_path(scope).is_ok_and(|p| p.is_file())
}

/// Whether the user's service is the LaunchAgent of the app (`Paxon.app/Contents/Library/
/// LaunchAgents`, run by `SMAppService`): from macOS 13 on, for `paxon-core` of the app
/// with the default settings (the app's plist names no other).
fn login_item(setup: &Setup) -> Option<()> {
    let contents = setup.program.parent()?.parent()?;
    let bundled = contents.join("Library/LaunchAgents").join(format!("{LAUNCHD_LABEL}.plist"));
    let default = setup.config.is_none() && setup.listen.is_none();
    (default && bundled.is_file() && login_items::available()).then_some(())
}

/// `SMAppService` (macOS 13 and later).
mod login_items {
    use objc2::runtime::AnyClass;
    use objc2_foundation::NSString;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::LAUNCHD_LABEL;

    pub fn available() -> bool {
        AnyClass::get(c"SMAppService").is_some()
    }

    fn agent() -> objc2::rc::Retained<SMAppService> {
        let name = NSString::from_str(&format!("{LAUNCHD_LABEL}.plist"));
        // SAFETY: the class is there (available) and the name a plain string
        unsafe { SMAppService::agentServiceWithPlistName(&name) }
    }

    pub fn register() -> Result<String, String> {
        let agent = agent();
        // SAFETY: a service of this app
        unsafe { agent.registerAndReturnError() }
            .map_err(|e| format!("Login Items: {}", e.localizedDescription()))?;
        // SAFETY: as above
        Ok(match unsafe { agent.status() } {
            SMAppServiceStatus::RequiresApproval => {
                "the user service is set up; it runs once allowed in System Settings › \
                 General › Login Items"
                    .into()
            }
            _ => "the user service runs (System Settings › General › Login Items)".into(),
        })
    }

    pub fn unregister() -> Result<(), String> {
        let agent = agent();
        // SAFETY: a service of this app
        match unsafe { agent.status() } {
            SMAppServiceStatus::NotRegistered | SMAppServiceStatus::NotFound => Ok(()),
            // SAFETY: as above
            _ => unsafe { agent.unregisterAndReturnError() }
                .map_err(|e| format!("Login Items: {}", e.localizedDescription())),
        }
    }

    pub fn status() -> &'static str {
        // SAFETY: a service of this app
        match unsafe { agent().status() } {
            SMAppServiceStatus::Enabled => "enabled",
            SMAppServiceStatus::RequiresApproval => "waiting to be allowed",
            SMAppServiceStatus::NotRegistered => "not registered",
            _ => "not found",
        }
    }
}

/// The account `_paxon` and its group, made with `dscl` if missing (an ID below 500
/// that neither a user nor a group has).
fn account() -> Result<(), String> {
    let user = format!("/Users/{MAC_ACCOUNT}");
    if command("dscl", &[".", "-read", &user]).is_ok() {
        return Ok(());
    }
    let taken = |kind: &str, attr: &str| -> Result<Vec<u32>, String> {
        let out = command("dscl", &[".", "-list", kind, attr])?;
        Ok(out.lines().filter_map(|l| l.split_whitespace().last()?.parse().ok()).collect())
    };
    let mut used = taken("/Users", "UniqueID")?;
    used.extend(taken("/Groups", "PrimaryGroupID")?);
    let id = (300..500)
        .find(|i| !used.contains(i))
        .ok_or("no free ID below 500 for the account")?
        .to_string();
    let group = format!("/Groups/{MAC_ACCOUNT}");
    for (path, attr, value) in [
        (&group, "PrimaryGroupID", id.as_str()),
        (&group, "RealName", "Paxon NT core"),
        (&user, "UniqueID", id.as_str()),
        (&user, "PrimaryGroupID", id.as_str()),
        (&user, "UserShell", "/usr/bin/false"),
        (&user, "NFSHomeDirectory", "/var/empty"),
        (&user, "RealName", "Paxon NT core"),
        (&user, "IsHidden", "1"),
    ] {
        command("dscl", &[".", "-create", path, attr, value])?;
    }
    Ok(())
}
