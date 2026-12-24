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
/// The account of the system service on Linux.
pub const LINUX_ACCOUNT: &str = "paxon";
/// The account of the system service on macOS.
pub const MAC_ACCOUNT: &str = "_paxon";
/// The program as the Linux packages install it.
pub const LINUX_PROGRAM: &str = "/usr/bin/paxon-core";
/// The data of the Linux system service (`StateDirectory=paxon`).
pub const LINUX_DATA: &str = "/var/lib/paxon";
/// The data of the macOS system service.
pub const MAC_DATA: &str = "/Library/Application Support/Paxon NT";
/// The folder of the Windows system service below `%ProgramData%`.
pub const WINDOWS_DATA: &str = "Paxon NT";
/// The settings file in the data folder of a system service.
pub const SETTINGS_FILE: &str = "paxon.toml";
/// How long the service has to end (the links are kept first): systemd, launchd, Windows.
pub const STOP_SECS: u32 = 40;
/// The waits before a restart after a failure: first, then later ones.
pub const RESTART_SECS: (u32, u32) = (5, 30);
/// systemd's watchdog: the service reports at half of it.
pub const WATCHDOG_SECS: u32 = 30;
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

/// The settings file of the system service on this system.
pub fn system_config() -> PathBuf {
    system_data().join(SETTINGS_FILE)
}

/// The data folder of the system service on this system.
pub fn system_data() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
        base.join(WINDOWS_DATA)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(MAC_DATA)
    } else {
        PathBuf::from(LINUX_DATA)
    }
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
                "CapabilityBoundingSet=\n\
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
        crate::upgrade::LINUX_REQUEST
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
        crate::upgrade::LINUX_REQUEST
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
/// watchdog). Nothing outside a service.
pub fn ready() {
    #[cfg(windows)]
    windows::ready();
    #[cfg(target_os = "linux")]
    notify::ready();
}

/// The core ends (systemd: `STOPPING=1`).
pub fn stopping() {
    #[cfg(target_os = "linux")]
    notify::send("STOPPING=1");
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
    let out = crate::quiet::command(program)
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

/// The settings whose data the system service takes over when it is set up (K-9).
static TAKE_DATA: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `--take-data FILE`: the system service set up next takes over the data of these settings.
pub fn take_data_from(settings: PathBuf) {
    *TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()) = Some(settings);
}

/// Takes the data over into the system service's folder (made before, the service not yet
/// started), if asked; on Linux and macOS made the service account's (`account`).
#[cfg_attr(not(any(windows, target_os = "linux", target_os = "macos")), allow(dead_code))]
fn take_data(account: Option<&str>) -> Result<String, String> {
    let Some(from) = TAKE_DATA.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return Ok(String::new());
    };
    let said = crate::takeover::take_data(&from, &system_config())?;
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

#[cfg(target_os = "linux")]
mod notify {
    //! systemd's notification (`sd_notify`) over the datagram socket `NOTIFY_SOCKET`, without
    //! libsystemd: `READY=1` once the core listens, `WATCHDOG=1` at half of `WATCHDOG_USEC`,
    //! `STOPPING=1` at the end.

    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};
    use std::time::Duration;

    /// Sends `state` to `socket` (a path, or an abstract name after `@`).
    pub fn send_to(socket: &str, state: &str) -> std::io::Result<()> {
        let s = UnixDatagram::unbound()?;
        if let Some(name) = socket.strip_prefix('@') {
            let addr = SocketAddr::from_abstract_name(name.as_bytes())?;
            s.send_to_addr(state.as_bytes(), &addr)?;
        } else {
            s.send_to(state.as_bytes(), socket)?;
        }
        Ok(())
    }

    /// Sends `state` to systemd, if it started the program and waits for it.
    pub fn send(state: &str) -> bool {
        match std::env::var("NOTIFY_SOCKET") {
            Ok(socket) if !socket.is_empty() => send_to(&socket, state).is_ok(),
            _ => false,
        }
    }

    /// The interval of the watchdog for this process: half of `WATCHDOG_USEC`.
    pub fn watchdog_interval(usec: Option<&str>, pid: Option<&str>) -> Option<Duration> {
        if pid.is_some_and(|p| p.parse::<u32>().ok() != Some(std::process::id())) {
            return None;
        }
        let usec = usec?.parse::<u64>().ok().filter(|u| *u > 0)?;
        Some(Duration::from_micros(usec / 2))
    }

    pub fn ready() {
        if !send("READY=1\nSTATUS=listening") {
            return;
        }
        let usec = std::env::var("WATCHDOG_USEC").ok();
        let pid = std::env::var("WATCHDOG_PID").ok();
        if let Some(every) = watchdog_interval(usec.as_deref(), pid.as_deref()) {
            let _ = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
                loop {
                    std::thread::sleep(every);
                    send("WATCHDOG=1");
                }
            });
        }
    }
}

#[cfg(target_os = "linux")]
mod systemd {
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
                crate::log::error(&e);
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
        let mut said = String::new();
        if std::env::var_os("APPIMAGE").is_some() {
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
            said += &take_data(Some(LINUX_ACCOUNT))?;
            // the windows of the group's members take the service's core (K-11)
            said += &match installing_user() {
                Some(u) if command("usermod", &["-aG", LINUX_ACCOUNT, &u]).is_ok() => {
                    format!("{u} is in the group {LINUX_ACCOUNT}: {}\n", group_note())
                }
                _ => format!("{}\n", group_note()),
            };
        }
        systemctl(scope, &["daemon-reload"])?;
        systemctl(scope, &["enable", "--now", UNIT])?;
        said += &format!("the {} service runs ({UNIT})", scope.word());
        if scope == Scope::User {
            said += "\nto run it without a login as well: loginctl enable-linger";
        } else {
            said += &format!("\nits settings: {}", system_config().display());
        }
        Ok(said)
    }
}

#[cfg(target_os = "macos")]
mod launchd {
    //! launchd: a LaunchAgent in `~/Library/LaunchAgents` (domain `gui/<uid>`) or a
    //! LaunchDaemon in `/Library/LaunchDaemons` (domain `system`) under the account `_paxon`.

    use super::*;

    fn domain(scope: Scope) -> String {
        match scope {
            // SAFETY: no arguments, no state
            Scope::User => format!("gui/{}", unsafe { libc::getuid() }),
            Scope::System => "system".into(),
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
                    account()?;
                    let data = Path::new(MAC_DATA);
                    std::fs::create_dir_all(data).map_err(|e| format!("{MAC_DATA}: {e}"))?;
                    command("chown", &[&format!("{MAC_ACCOUNT}:{MAC_ACCOUNT}"), MAC_DATA])?;
                    command("chmod", &["750", MAC_DATA])?;
                    said += &take_data(Some(MAC_ACCOUNT))?;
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
                let _ = command("launchctl", &["bootout", &service]);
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
}

#[cfg(windows)]
pub(crate) mod acl;
#[cfg(windows)]
pub(crate) mod windows;

/// `--install-update-helper` (Windows, for the installer on an update): sets up the service
/// of the update helper beside the system service.
pub fn install_update_helper() -> Result<String, String> {
    #[cfg(windows)]
    return windows::install_helper()
        .map(|()| format!("service {} set up", crate::upgrade::WINDOWS_HELPER));
    #[cfg(not(windows))]
    Err("only on Windows".into())
}

#[cfg(test)]
mod tests;
