//! `paxon-core` as a service: it starts with the system (or the user's login), runs without
//! any client, starts again after a crash and never ends with its last client; only the
//! service manager or a client ("end the core") ends it, and then with the links kept as at
//! every end.
//!
//! ```text
//! paxon-core --install-service [--system|--user] [--config FILE] [--listen ADDRESS]
//! paxon-core --uninstall-service [--system|--user]
//! paxon-core --service-status [--system|--user]
//! paxon-core --service [--config FILE] [--listen ADDRESS]    (as the service manager runs it)
//! ```
//!
//! Two kinds ([`Scope`]): the *system service* runs without a login under an account of its
//! own with its data in a folder of the system ([`system_config`]); the *user service* runs
//! in the user's account with the user's settings, sound card and rights.
//!
//! - Windows: the system service is a service of the service control manager (`PaxonCore`,
//!   "Paxon NT Core", automatic with delayed start, restarted after a failure, account
//!   `NT AUTHORITY\LocalService`, data in `%ProgramData%\Paxon NT`). Windows has no user
//!   services: the user's is a task of the task scheduler started at the user's logon.
//! - Linux: systemd units ([`Setup::systemd_unit`]), `Type=notify` with a watchdog; the
//!   system service runs under the account `paxon` (`sysusers.d`) with its data in
//!   `/var/lib/paxon`. Packages carry the units (`packaging/linux`); `--install-service`
//!   uses them, or writes units of its own for another program path (tar.gz, AppImage) or
//!   other options. Other init systems run `paxon-core --service` (or `--foreground`), which
//!   logs to stderr and ends cleanly on SIGTERM (`packaging/linux/paxon-core.openrc`).
//! - macOS: launchd, a LaunchAgent `app.paxon.core` for the user (recommended: only a user's
//!   session gets the microphone for the soundmodem), a LaunchDaemon under the account
//!   `_paxon` with its data in `/Library/Application Support/Paxon NT` for the system.
//!
//! The service reports itself started only once it listens ([`ready`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use paxon_base::paths::*;

/// The name of the Windows service.
pub const WINDOWS_NAME: &str = "PaxonCore";
/// The name the service is shown with (Windows service, task, units).
pub const DISPLAY_NAME: &str = "Paxon NT Core";
/// What the service is (Windows service, units).
pub const DESCRIPTION: &str =
    "The Paxon NT packet radio core: ports, connections and channels for the Paxon windows.";
/// The name of the Windows task of the user service.
pub const TASK_NAME: &str = "Paxon NT Core";
/// The systemd unit, system and user.
pub const UNIT: &str = "paxon-core.service";
/// The path unit of the Linux packages' update helper.
pub const UPDATE_PATH_UNIT: &str = "paxon-core-update.path";
/// The service of the Linux packages' update helper.
pub const UPDATE_SERVICE_UNIT: &str = "paxon-core-update.service";
/// The launchd label.
pub const LAUNCHD_LABEL: &str = "app.paxon.core";
/// The bundle of the macOS app the core is part of.
pub const BUNDLE_ID: &str = "app.paxon.Paxon";
/// How long the service has to end (the links are kept first): systemd, launchd, Windows.
pub const STOP_SECS: u32 = 40;
/// The waits before a restart after a failure: first, then later ones.
pub const RESTART_SECS: (u32, u32) = (5, 30);
/// systemd's watchdog: the service reports at half of it.
pub const WATCHDOG_SECS: u32 = 30;
/// A core that has not gone round for so long hangs: its service no longer reports to the
/// watchdog, which starts it anew. Long, as a small computer may take its time over a slow card.
pub const HANGS: Duration = Duration::from_secs(120);
/// In every file `--install-service` writes; `--uninstall-service` removes only such files.
pub const MARK: &str = "written by paxon-core --install-service";

/// The kind of service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Without a login, under an account of its own, with its data in a folder of the system.
    System,
    /// In the user's account with the user's settings (at the login).
    User,
}

impl Scope {
    /// Without `--system` or `--user`: the user service on macOS (only it gets the
    /// microphone), else the system service.
    pub fn default_here() -> Scope {
        if cfg!(target_os = "macos") { Scope::User } else { Scope::System }
    }

    /// "system" or "user".
    pub fn word(self) -> &'static str {
        match self {
            Scope::System => "system",
            Scope::User => "user",
        }
    }
}

/// What the command line asks of the service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manage {
    Install,
    Uninstall,
    Status,
}

/// A service to set up: which kind, which program, with which options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub scope: Scope,
    /// The program the service runs.
    pub program: PathBuf,
    /// `--config`; the system service has its own settings without it ([`system_config`]).
    pub config: Option<PathBuf>,
    /// `--listen`.
    pub listen: Option<String>,
}

/// The exit code of a system service whose settings file cannot be read (`EX_CONFIG` of
/// sysexits.h). It is started again like after any other error, so it runs once the file is
/// mended.
pub const UNUSABLE_SETTINGS: u8 = 78;

impl Setup {
    /// The service for this program (the AppImage's file for an AppImage).
    pub fn here(
        scope: Option<Scope>,
        config: Option<PathBuf>,
        listen: Option<String>,
    ) -> Result<Setup, String> {
        let program = match std::env::var_os("APPIMAGE").filter(|_| cfg!(target_os = "linux")) {
            Some(p) => PathBuf::from(p),
            None => std::env::current_exe().map_err(|e| format!("the program's path: {e}"))?,
        };
        let config = config.map(|c| std::path::absolute(&c).unwrap_or(c));
        Ok(Setup { scope: scope.unwrap_or_else(Scope::default_here), program, config, listen })
    }

    /// The settings file the service runs with: `--config` or, for the system service, its
    /// own; None for the user's default settings.
    pub fn settings(&self) -> Option<PathBuf> {
        match (&self.config, self.scope) {
            (Some(c), _) => Some(c.clone()),
            (None, Scope::System) => Some(system_config()),
            (None, Scope::User) => None,
        }
    }

    /// The arguments the service runs the program with.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec!["--service".to_string()];
        if let Some(c) = self.settings() {
            a.push("--config".into());
            a.push(c.to_string_lossy().into_owned());
        }
        if let Some(l) = &self.listen {
            a.push("--listen".into());
            a.push(l.clone());
        }
        a
    }

    /// The command line of the Windows service: the program and its arguments, quoted.
    pub fn windows_command_line(&self) -> String {
        let mut line = quote_windows(&self.program.to_string_lossy());
        for a in self.args() {
            line.push(' ');
            line.push_str(&quote_windows(&a));
        }
        line
    }

    /// The arguments of the Windows task (without the program).
    fn windows_task_args(&self) -> String {
        self.args().iter().map(|a| quote_windows(a)).collect::<Vec<_>>().join(" ")
    }

    /// The systemd unit; `written` marks it as written by `--install-service`.
    pub fn systemd_unit(&self, written: bool) -> String {
        let mut exec = quote_systemd(&self.program.to_string_lossy());
        for a in self.args() {
            exec.push(' ');
            exec.push_str(&quote_systemd(&a));
        }
        let mut u = String::new();
        match self.scope {
            Scope::System => u.push_str(&format!(
                "# Paxon NT: the core (paxon-core) as a system service under the account \
                 {LINUX_ACCOUNT},\n# with its data in {LINUX_DATA}. Switched on by \
                 `paxon-core --install-service --system`\n# or `systemctl enable --now {UNIT}`.\n"
            )),
            Scope::User => u.push_str(&format!(
                "# Paxon NT: the core (paxon-core) as a service of the user, with the user's \
                 settings.\n# Switched on by `paxon-core --install-service --user` or\n\
                 # `systemctl --user enable --now {UNIT}`; without a login it runs after\n\
                 # `loginctl enable-linger`.\n"
            )),
        }
        if written {
            u.push_str(&format!("# {MARK}\n"));
        }
        u.push_str("[Unit]\nDescription=Paxon NT core (packet radio)\n");
        u.push_str("Documentation=https://www.paxon.app/\n");
        if self.scope == Scope::System {
            u.push_str("Wants=network-online.target\nAfter=network-online.target sound.target\n");
            // the packages' update helper watches for requests while the core runs
            if self.program == Path::new(LINUX_PROGRAM) {
                u.push_str(&format!("Wants={UPDATE_PATH_UNIT}\n"));
            }
        }
        u.push_str("\n[Service]\nType=notify\nNotifyAccess=main\n");
        u.push_str(&format!("ExecStart={exec}\n"));
        if self.scope == Scope::System {
            u.push_str(&format!("User={LINUX_ACCOUNT}\nGroup={LINUX_ACCOUNT}\n"));
            u.push_str("StateDirectory=paxon\nStateDirectoryMode=0750\n");
            u.push_str(&format!("WorkingDirectory={LINUX_DATA}\nUMask=0027\n"));
        }
        let (first, later) = RESTART_SECS;
        u.push_str(&format!(
            "Restart=on-failure\nRestartSec={first}\nRestartSteps=1\nRestartMaxDelaySec={later}\n\
             WatchdogSec={WATCHDOG_SECS}\nTimeoutStopSec={STOP_SECS}\n"
        ));
        if self.scope == Scope::System {
            u.push_str(
                "# none of root's rights; AXIP devices need a raw socket, given to them alone with\n\
                 # `systemctl edit paxon-core.service`:\n\
                 # [Service]\n\
                 # CapabilityBoundingSet=CAP_NET_RAW\n\
                 # AmbientCapabilities=CAP_NET_RAW\n\
                 CapabilityBoundingSet=\n\
                 NoNewPrivileges=yes\nProtectSystem=strict\nProtectHome=read-only\nPrivateTmp=yes\n",
            );
            // settings elsewhere: the core writes there (settings, state, lock, clients)
            match self.config.as_deref().and_then(Path::parent) {
                Some(dir) if dir != Path::new(LINUX_DATA) => u.push_str(&format!(
                    "ReadWritePaths={}\n",
                    quote_systemd(&dir.to_string_lossy())
                )),
                _ => u.push_str(&format!(
                    "# folders for received files outside {LINUX_DATA}, for example:\n\
                     # ReadWritePaths=/srv/paxon\n"
                )),
            }
        }
        let wanted = if self.scope == Scope::System { "multi-user" } else { "default" };
        u.push_str(&format!("\n[Install]\nWantedBy={wanted}.target\n"));
        u
    }

    /// The launchd property list; `bundled`: the LaunchAgent inside `Paxon.app` (for
    /// `SMAppService`), with the program relative to the bundle.
    pub fn launchd_plist(&self, bundled: bool, written: bool) -> String {
        let mut p = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        );
        let what = match self.scope {
            Scope::User => "the user's LaunchAgent",
            Scope::System => "the system's LaunchDaemon",
        };
        p.push_str(&format!("<!-- Paxon NT: the core (paxon-core) as {what} -->\n"));
        if written {
            p.push_str(&format!("<!-- {MARK} -->\n"));
        }
        p.push_str("<plist version=\"1.0\">\n<dict>\n");
        let key = |p: &mut String, k: &str| p.push_str(&format!("\t<key>{k}</key>\n"));
        let string = |p: &mut String, v: &str| {
            p.push_str(&format!("\t<string>{}</string>\n", escape_xml(v)));
        };
        key(&mut p, "Label");
        string(&mut p, LAUNCHD_LABEL);
        if bundled {
            key(&mut p, "BundleProgram");
            string(&mut p, "Contents/MacOS/paxon-core");
            key(&mut p, "AssociatedBundleIdentifiers");
            string(&mut p, BUNDLE_ID);
        }
        key(&mut p, "ProgramArguments");
        p.push_str("\t<array>\n");
        let first =
            if bundled { "paxon-core".to_string() } else { self.program.to_string_lossy().into() };
        for a in std::iter::once(first).chain(self.args()) {
            p.push_str(&format!("\t\t<string>{}</string>\n", escape_xml(&a)));
        }
        p.push_str("\t</array>\n");
        if self.scope == Scope::System {
            key(&mut p, "UserName");
            string(&mut p, MAC_ACCOUNT);
            key(&mut p, "GroupName");
            string(&mut p, MAC_ACCOUNT);
            key(&mut p, "WorkingDirectory");
            string(&mut p, MAC_DATA);
        }
        key(&mut p, "RunAtLoad");
        p.push_str("\t<true/>\n");
        // started again after a failure, not after a wanted end
        key(&mut p, "KeepAlive");
        p.push_str("\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n");
        key(&mut p, "ThrottleInterval");
        p.push_str(&format!("\t<integer>{}</integer>\n", RESTART_SECS.0));
        key(&mut p, "ExitTimeOut");
        p.push_str(&format!("\t<integer>{STOP_SECS}</integer>\n"));
        p.push_str("</dict>\n</plist>\n");
        p
    }

    /// The Windows task of the user service, started at the logon of `user`
    /// (`DOMAIN\name`), restarted after a failure, without a time limit.
    pub fn windows_task_xml(&self, user: &str) -> String {
        let user = escape_xml(user);
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
             <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\n\
             \x20 <RegistrationInfo>\n\
             \x20   <Description>{desc} ({MARK})</Description>\n\
             \x20 </RegistrationInfo>\n\
             \x20 <Triggers>\n\
             \x20   <LogonTrigger>\n\
             \x20     <Enabled>true</Enabled>\n\
             \x20     <UserId>{user}</UserId>\n\
             \x20   </LogonTrigger>\n\
             \x20 </Triggers>\n\
             \x20 <Principals>\n\
             \x20   <Principal id=\"Author\">\n\
             \x20     <UserId>{user}</UserId>\n\
             \x20     <LogonType>InteractiveToken</LogonType>\n\
             \x20     <RunLevel>LeastPrivilege</RunLevel>\n\
             \x20   </Principal>\n\
             \x20 </Principals>\n\
             \x20 <Settings>\n\
             \x20   <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n\
             \x20   <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n\
             \x20   <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n\
             \x20   <AllowHardTerminate>true</AllowHardTerminate>\n\
             \x20   <StartWhenAvailable>false</StartWhenAvailable>\n\
             \x20   <IdleSettings>\n\
             \x20     <StopOnIdleEnd>false</StopOnIdleEnd>\n\
             \x20     <RestartOnIdle>false</RestartOnIdle>\n\
             \x20   </IdleSettings>\n\
             \x20   <AllowStartOnDemand>true</AllowStartOnDemand>\n\
             \x20   <Enabled>true</Enabled>\n\
             \x20   <Hidden>false</Hidden>\n\
             \x20   <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\n\
             \x20   <Priority>5</Priority>\n\
             \x20   <RestartOnFailure>\n\
             \x20     <Interval>PT1M</Interval>\n\
             \x20     <Count>3</Count>\n\
             \x20   </RestartOnFailure>\n\
             \x20 </Settings>\n\
             \x20 <Actions Context=\"Author\">\n\
             \x20   <Exec>\n\
             \x20     <Command>{program}</Command>\n\
             \x20     <Arguments>{args}</Arguments>\n\
             \x20   </Exec>\n\
             \x20 </Actions>\n\
             </Task>\n",
            desc = escape_xml(DESCRIPTION),
            program = escape_xml(&self.program.to_string_lossy()),
            args = escape_xml(&self.windows_task_args()),
        )
    }
}

/// The `sysusers.d` file of the Linux system service: the account `paxon` with the groups
/// of serial ports (`dialout`, Arch: `uucp`), sound cards and USB devices.
pub fn sysusers(written: bool) -> String {
    let mut s = format!(
        "# The account of the Paxon NT core as a system service ({UNIT}): serial ports\n\
         # (dialout, on Arch uucp), sound cards (audio), USB modems and CM108 PTT (plugdev).\n"
    );
    if written {
        s.push_str(&format!("# {MARK}\n"));
    }
    s.push_str(&format!("u {LINUX_ACCOUNT} - \"Paxon NT core\" {LINUX_DATA}\n"));
    for group in ["dialout", "uucp", "audio", "plugdev"] {
        s.push_str(&format!("m {LINUX_ACCOUNT} {group}\n"));
    }
    s
}

/// The path unit of the Linux packages' update helper ([`crate::upgrade`]): a request of the
/// core starts [`update_service_unit`].
pub fn update_path_unit() -> String {
    format!(
        "# Paxon NT: the update helper of the packages waits for a request of the core\n\
         # ({UNIT}, which wants this unit): a window on another computer asked it to\n\
         # install a newer release.\n\
         [Unit]\nDescription=Paxon NT core: requests to update\n\
         Documentation=https://www.paxon.app/\n\n\
         [Path]\nPathExists={}\nUnit={UPDATE_SERVICE_UNIT}\n",
        LINUX_REQUEST
    )
}

/// The service of the Linux packages' update helper: as root, it takes the version out of
/// the request, downloads the packages of that release from GitHub, checks them and installs
/// them with the package manager, which restarts the core.
pub fn update_service_unit() -> String {
    format!(
        "# Paxon NT: the update helper of the packages (root), started by\n\
         # {UPDATE_PATH_UNIT}: takes nothing from the core but the version, downloads and\n\
         # checks the packages of that release itself and installs them.\n\
         [Unit]\nDescription=Paxon NT core: install the release asked for\n\
         Documentation=https://www.paxon.app/\n\
         Wants=network-online.target\nAfter=network-online.target\n\n\
         [Service]\nType=oneshot\n\
         ExecStart={LINUX_PROGRAM} --apply-update {}\nTimeoutStartSec=30min\n",
        LINUX_REQUEST
    )
}

/// The `tmpfiles.d` file of the Linux system service: its data folder.
pub fn tmpfiles(written: bool) -> String {
    let mut s = format!("# The data of the Paxon NT core as a system service ({UNIT}).\n");
    if written {
        s.push_str(&format!("# {MARK}\n"));
    }
    s.push_str(&format!("d {LINUX_DATA} 0750 {LINUX_ACCOUNT} {LINUX_ACCOUNT} -\n"));
    s
}

/// An argument quoted for a Windows command line (`CommandLineToArgvW`).
pub fn quote_windows(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '"']) {
        return arg.to_string();
    }
    let mut q = String::from("\"");
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                q.push_str(&"\\".repeat(backslashes * 2 + 1));
                q.push('"');
                backslashes = 0;
            }
            _ => {
                q.push_str(&"\\".repeat(backslashes));
                q.push(c);
                backslashes = 0;
            }
        }
    }
    q.push_str(&"\\".repeat(backslashes * 2));
    q.push('"');
    q
}

/// An argument quoted for systemd's `ExecStart=` (`%` and `$` are its specifiers).
pub fn quote_systemd(arg: &str) -> String {
    let text = arg.replace('%', "%%").replace('$', "$$");
    if !text.is_empty() && !text.contains([' ', '\t', '"', '\'', '\\', ';']) {
        return text;
    }
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Text for XML.
pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The core listens: the service has started (Windows: running; systemd: `READY=1` and the
/// watchdog, for as long as `alive` says so). Nothing outside a service.
pub fn ready(alive: impl Fn() -> bool + Send + 'static) {
    #[cfg(windows)]
    windows::ready();
    #[cfg(target_os = "linux")]
    notify::ready(alive);
    #[cfg(not(target_os = "linux"))]
    let _ = alive;
}

/// The core ends (systemd: `STOPPING=1`).
pub fn stopping() {
    #[cfg(target_os = "linux")]
    notify::stopping();
}

/// Runs the core `run`: with `service` on Windows as the service the service control
/// manager has started (or as the user's task); elsewhere as it is.
pub fn run_as(
    service: bool,
    run: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    #[cfg(windows)]
    if service {
        return windows::dispatch(Box::new(run));
    }
    let _ = service;
    run()
}

/// `--install-service`, `--uninstall-service`, `--service-status`: what was done, for the
/// user.
pub fn manage(what: Manage, setup: &Setup) -> Result<String, String> {
    #[cfg(windows)]
    let done = windows::manage(what, setup);
    #[cfg(target_os = "linux")]
    let done = systemd::manage(what, setup);
    #[cfg(target_os = "macos")]
    let done = launchd::manage(what, setup);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let done = {
        let _ = (what, setup);
        Err("no service manager known here: run `paxon-core --service` from the init system".into())
    };
    done
}

/// Whether the service of `scope` is set up on this computer (for the window, K-8).
pub fn installed(scope: Scope) -> bool {
    #[cfg(windows)]
    let set_up = windows::installed(scope);
    #[cfg(target_os = "linux")]
    let set_up = systemd::installed(scope);
    #[cfg(target_os = "macos")]
    let set_up = launchd::installed(scope);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let set_up = {
        let _ = scope;
        false
    };
    set_up
}

/// Whether the service of `scope` runs now, as far as the service manager tells (systemd);
/// elsewhere whether it is set up ([`installed`]). For a window that cannot look into the
/// service's data folder (K-11).
pub fn active(scope: Scope) -> bool {
    #[cfg(target_os = "linux")]
    let runs = systemd::active(scope);
    #[cfg(not(target_os = "linux"))]
    let runs = installed(scope);
    runs
}

/// Whether this program may change the service of `scope` and its settings: the system's takes
/// administrator rights. `command` is what was asked for, named in the message.
pub fn may_change(scope: Scope, command: &str) -> Result<(), String> {
    if scope == Scope::User {
        return Ok(());
    }
    #[cfg(windows)]
    let may = {
        let _ = command;
        windows::may_change()
    };
    #[cfg(unix)]
    // SAFETY: no arguments, no state
    let may = match unsafe { libc::geteuid() } {
        0 => Ok(()),
        _ => Err(format!("the system service needs root: sudo paxon-core {command}")),
    };
    #[cfg(not(any(windows, unix)))]
    let may = {
        let _ = command;
        Ok(())
    };
    may
}

/// Stops the service of `scope` for a change of its settings, if it runs or tries to again and
/// again (its settings unusable): whether it did. [`start`] it afterwards. On macOS it runs on
/// until then. Not for the user's task on Windows: false.
pub fn stop(scope: Scope) -> Result<bool, String> {
    #[cfg(windows)]
    let ran = windows::stop(scope);
    #[cfg(target_os = "linux")]
    let ran = systemd::stop(scope);
    #[cfg(target_os = "macos")]
    let ran = Ok(launchd::runs(scope));
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let ran = {
        let _ = scope;
        Ok(false)
    };
    ran
}

/// Starts the service of `scope`, which is set up, with its settings as they are now, and
/// waits until it runs (not on macOS).
pub fn start(scope: Scope) -> Result<(), String> {
    #[cfg(windows)]
    let started = windows::start(scope);
    #[cfg(target_os = "linux")]
    let started = systemd::start(scope);
    #[cfg(target_os = "macos")]
    let started = launchd::start(scope);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let started = {
        let _ = scope;
        Err("no service manager known here".into())
    };
    started
}

/// Restarts the core with the process ID `pid` if it is that of the user's service (Linux),
/// with the program installed now; whether it was and runs again. Ended by a client instead, it
/// would stay away until the next login: systemd starts only a failed one again.
pub fn restart_user_core(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    let restarted = systemd::restart_user_core(pid);
    #[cfg(not(target_os = "linux"))]
    let restarted = {
        let _ = pid;
        false
    };
    restarted
}

/// Runs a program of the system and fails with its output unless it succeeds.
#[cfg_attr(not(any(windows, unix)), allow(dead_code))]
fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let shown = || format!("{program} {}", args.join(" "));
    let out = paxon_base::quiet::command(program)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {e}", shown()))?;
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{} failed ({}): {}", shown(), out.status, text.trim()))
    }
}

/// Writes a file this program owns ([`MARK`]), with its folder.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Removes a file `--install-service` has written (one with [`MARK`]); others stay.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
fn remove_written(path: &Path) -> Result<bool, String> {
    match std::fs::read_to_string(path) {
        Ok(t) if t.contains(MARK) => {
            std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The settings whose data the system service takes over when it is set up (K-9), and whether
/// they replace what it has.
static TAKE_DATA: std::sync::Mutex<Option<(PathBuf, bool)>> = std::sync::Mutex::new(None);

/// `--take-data FILE`: the system service set up next takes over the data of these settings;
/// `replace` (`--replace-data`): in place of those it has.
pub fn take_data_from(settings: PathBuf, replace: bool) {
    *TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()) = Some((settings, replace));
}

/// Whether the service's data are to be replaced: it must not run meanwhile.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
fn replaces_data() -> bool {
    TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|t| t.1)
}

/// Err: the service of `scope` cannot run this program. The system's may not mount an AppImage
/// (`NoNewPrivileges`), nor may its account reach one in the user's home.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn can_run(scope: Scope, appimage: bool) -> Result<(), String> {
    if scope == Scope::System && appimage {
        return Err("the system service cannot run an AppImage: install the package or take \
                    paxon-core from the tar.gz, or set up the user's service (--user)"
            .into());
    }
    Ok(())
}

/// Whether [`take_data`] can do what it is asked, before anything of the service is set up: a
/// refusal afterwards would leave half a service.
#[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
fn can_take_data() -> Result<(), String> {
    match &*TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((from, replace)) => {
            crate::takeover::check(from, &system_config(), *replace).map(|_| ())
        }
        None => Ok(()),
    }
}

/// Takes the data over into the system service's folder (made before, the service not yet
/// started), if asked; on Linux and macOS made the service account's (`account`).
#[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
fn take_data(account: Option<&str>) -> Result<String, String> {
    let Some((from, replace)) = TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return Ok(String::new());
    };
    let said = crate::takeover::take_data(&from, &system_config(), replace)?;
    if let Some(a) = account {
        let data = system_data();
        command("chown", &["-R", &format!("{a}:{a}"), &data.to_string_lossy()])?;
    }
    Ok(said + "\n")
}

/// The user who set up the system service with sudo or pkexec (not root itself).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn installing_user() -> Option<String> {
    let sudo = std::env::var("SUDO_USER").ok().filter(|u| !u.is_empty() && u != "root");
    sudo.or_else(|| {
        // pkexec tells the user's ID
        let uid = std::env::var("PKEXEC_UID").ok()?;
        let name = command("id", &["-nu", &uid]).ok()?.trim().to_string();
        (!name.is_empty() && name != "root").then_some(name)
    })
}

/// What the members of the system service's group get, and how others join it (K-11).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn group_note() -> String {
    let add = if cfg!(target_os = "macos") {
        format!("sudo dseditgroup -o edit -a NAME -t user {MAC_ACCOUNT}")
    } else {
        format!("sudo usermod -aG {LINUX_ACCOUNT} NAME")
    };
    format!(
        "the windows of the group's members take the service's core after their next login; \
         others join with: {add}"
    )
}

#[cfg(windows)]
pub(crate) mod acl;
#[cfg(target_os = "macos")]
mod launchd;
#[cfg(target_os = "linux")]
mod notify;
#[cfg(target_os = "linux")]
mod systemd;
#[cfg(windows)]
pub(crate) mod windows;

/// `--install-update-helper` (Windows, for the installer on an update): sets up the service
/// of the update helper beside the system service, which runs this program from now on.
pub fn install_update_helper() -> Result<String, String> {
    #[cfg(windows)]
    return windows::update_services().map(|()| format!("service {} set up", WINDOWS_HELPER));
    #[cfg(not(windows))]
    Err("only on Windows".into())
}

#[cfg(test)]
mod tests;
