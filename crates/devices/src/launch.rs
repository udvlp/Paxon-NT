//! Starting a TNC program such as Direwolf when it does not run, as the FlexNet API started its
//! kernel: the device tries to connect, and when nobody listens on this computer it starts the
//! program and connects to it. The program is left running when Paxon ends (other programs may
//! use it too).

use std::io;
use std::net::ToSocketAddrs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The program Direwolf is started as unless the settings name another: found on the PATH.
pub const DIREWOLF_PROGRAM: &str = "direwolf";

/// A program that ended (or that runs but takes no connection) is started again at most this
/// often, so that a program that fails at once does not open a window every few seconds.
pub const RESTART_PAUSE: Duration = Duration::from_secs(60);

/// What to start: the program (a path or a name on the PATH; empty: [`DIREWOLF_PROGRAM`]) and
/// its configuration file (passed with `-c`; empty: the program looks for its own).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub config: String,
}

impl Launch {
    /// The program to run.
    pub fn program(&self) -> &str {
        let p = self.program.trim();
        if p.is_empty() { DIREWOLF_PROGRAM } else { p }
    }

    /// Its arguments.
    pub fn args(&self) -> Vec<String> {
        let c = self.config.trim();
        if c.is_empty() { Vec::new() } else { vec!["-c".to_string(), c.to_string()] }
    }

    /// As a command line for the log.
    pub fn command_line(&self) -> String {
        let quote = |s: &str| if s.contains(' ') { format!("\"{s}\"") } else { s.to_string() };
        let mut line = quote(self.program());
        for a in self.args() {
            line.push(' ');
            line.push_str(&quote(&a));
        }
        line
    }

    /// Starts the program: in a console window of its own on Windows (where Direwolf shows
    /// what it hears), in the folder of its configuration file if there is one; elsewhere in
    /// a process group of its own, so that it outlives a terminal's Ctrl+C.
    fn spawn(&self) -> io::Result<Child> {
        let mut cmd = Command::new(self.program());
        cmd.args(self.args()).stdin(Stdio::null());
        let config = self.config.trim();
        if let Some(dir) = Path::new(config).parent().filter(|d| !config.is_empty() && d.is_dir()) {
            cmd.current_dir(dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            /// CREATE_NEW_CONSOLE
            const NEW_CONSOLE: u32 = 0x0000_0010;
            cmd.creation_flags(NEW_CONSOLE);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        cmd.spawn()
    }
}

/// True if `address` ("host:port") is this computer: only a program here can be started.
pub fn is_local(address: &str) -> bool {
    address.to_socket_addrs().is_ok_and(|mut a| a.any(|a| a.ip().is_loopback()))
}

/// What the launcher did after a failed connect.
#[derive(Debug, PartialEq, Eq)]
pub enum Started {
    /// Nothing: no program to start, it runs already, or the last start is too recent.
    No,
    /// The program has been started (its command line).
    Yes(String),
}

/// Starts the program of a device when the device cannot connect, and remembers the process.
pub struct Launcher<S = fn(&Launch) -> io::Result<Child>> {
    launch: Launch,
    spawn: S,
    child: Option<Child>,
    started: Option<Instant>,
}

impl Launcher {
    pub fn new(launch: Launch) -> Self {
        Launcher::with_spawn(launch, Launch::spawn)
    }
}

impl<S: FnMut(&Launch) -> io::Result<Child>> Launcher<S> {
    /// With another way to start a process (tests).
    pub fn with_spawn(launch: Launch, spawn: S) -> Self {
        Launcher { launch, spawn, child: None, started: None }
    }

    /// The process started last still runs.
    fn running(&mut self) -> bool {
        match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// After a failed connect at `now`: starts the program unless the one started before still
    /// runs or was started less than [`RESTART_PAUSE`] ago. Err: it could not be started.
    pub fn after_failure(&mut self, now: Instant) -> io::Result<Started> {
        if self.running() || self.started.is_some_and(|t| now < t + RESTART_PAUSE) {
            return Ok(Started::No);
        }
        self.started = Some(now);
        self.child = None;
        let child = (self.spawn)(&self.launch)?;
        self.child = Some(child);
        Ok(Started::Yes(self.launch.command_line()))
    }

    /// The program started last has ended: its exit status, told once.
    pub fn ended(&mut self) -> Option<std::process::ExitStatus> {
        let status = self.child.as_mut().and_then(|c| c.try_wait().ok().flatten());
        if status.is_some() {
            self.child = None;
        }
        status
    }

    /// The command line it starts.
    pub fn command_line(&self) -> String {
        self.launch.command_line()
    }
}

/// A process that runs for half a minute unless it is killed (tests).
#[cfg(test)]
pub(crate) fn sleeper() -> io::Result<Child> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("ping");
        c.args(["-n", "30", "127.0.0.1"]);
        c
    } else {
        let mut c = Command::new("sleep");
        c.arg("30");
        c
    };
    cmd.stdout(Stdio::null()).spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_and_arguments() {
        let l = Launch::default();
        assert_eq!((l.program(), l.args()), (DIREWOLF_PROGRAM, vec![]));
        let l = Launch {
            program: " C:\\Direwolf\\direwolf.exe ".into(),
            config: "D:\\dw x.conf".into(),
        };
        assert_eq!(l.program(), "C:\\Direwolf\\direwolf.exe");
        assert_eq!(l.args(), ["-c", "D:\\dw x.conf"]);
        assert_eq!(l.command_line(), "C:\\Direwolf\\direwolf.exe -c \"D:\\dw x.conf\"");
    }

    #[test]
    fn only_this_computer() {
        assert!(is_local("localhost:8001"));
        assert!(is_local("127.0.0.1:8001"));
        assert!(is_local("[::1]:8001"));
        assert!(!is_local("192.0.2.7:8001"));
        assert!(!is_local(""));
    }

    /// A process that ends at once (this test binary listing no tests), or one that runs on.
    fn quick() -> io::Result<Child> {
        Command::new(std::env::current_exe()?)
            .args(["--list", "--exact", "no-such-test"])
            .stdout(Stdio::null())
            .spawn()
    }

    #[test]
    fn starts_once_and_again_only_after_the_pause() {
        let mut spawned = 0;
        let mut l = Launcher::with_spawn(Launch::default(), |_: &Launch| {
            spawned += 1;
            quick()
        });
        let t = Instant::now();
        assert_eq!(l.after_failure(t).unwrap(), Started::Yes("direwolf".into()));
        // it ends at once; still no new start within the pause
        let mut c = l.child.take().unwrap();
        c.wait().unwrap();
        l.child = Some(c);
        assert!(l.ended().is_some());
        assert!(l.ended().is_none(), "told once");
        assert_eq!(l.after_failure(t + Duration::from_secs(5)).unwrap(), Started::No);
        assert_eq!(l.after_failure(t + RESTART_PAUSE).unwrap(), Started::Yes("direwolf".into()));
        drop(l);
        assert_eq!(spawned, 2);
    }

    #[test]
    fn no_new_start_while_the_program_runs() {
        let mut l = Launcher::with_spawn(Launch::default(), |_: &Launch| sleeper());
        let t = Instant::now();
        assert!(matches!(l.after_failure(t).unwrap(), Started::Yes(_)));
        assert_eq!(l.after_failure(t + RESTART_PAUSE * 2).unwrap(), Started::No, "it runs");
        l.child.as_mut().unwrap().kill().unwrap();
        l.child.as_mut().unwrap().wait().unwrap();
        assert!(matches!(l.after_failure(t + RESTART_PAUSE * 2).unwrap(), Started::Yes(_)));
        l.child.as_mut().unwrap().kill().unwrap();
    }

    #[test]
    fn a_program_that_is_not_there_is_an_error() {
        let launch = Launch { program: "paxon-no-such-tnc-program".into(), config: String::new() };
        let mut l = Launcher::new(launch);
        assert!(l.after_failure(Instant::now()).is_err());
        // not again at once
        assert_eq!(l.after_failure(Instant::now()).unwrap(), Started::No);
    }
}
