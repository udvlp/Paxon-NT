//! A window installed from the Linux packages (deb, rpm, Arch) installs a new version itself.
//!
//! The window has no rights to install, so it runs the core program of the packages as root,
//! `pkexec /usr/bin/paxon-core --install-update VERSION` ([`Packages::install`]); the system's
//! dialog asks for the password. As the helper of the system service ([`paxon_system::upgrade`]), it
//! takes nothing but the version: it downloads the packages of that release itself, checks and
//! installs them. Where the system cannot ask (no `pkexec`, no agent of polkit in the session),
//! the release page has to do ([`Failure::NoWay`]).
//!
//! The programs running go on with their old files. The packages restart the core of the
//! system service; the window starts its own program again and ends, and the core of its
//! settings makes way for the new one ([`renew_core`], [`crate::link`]).

use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::lock;
use paxon_base::paths::LINUX_PROGRAM;
use paxon_base::{log, version};
use paxon_system::upgrade;

/// The window of the packages.
pub const WINDOW: &str = "/usr/bin/paxon";
/// Where `pkexec` is.
const PKEXEC: [&str; 2] = ["/usr/bin/pkexec", "/bin/pkexec"];
/// How many lines of what the helper said a failure tells.
const REASON_LINES: usize = 6;

/// The programs that install a new version of the packages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packages {
    /// `pkexec`.
    pub pkexec: PathBuf,
    /// The core program of the packages, which installs.
    pub core: PathBuf,
    /// The window of the packages, started again afterwards.
    pub window: PathBuf,
}

/// Why a new version was not installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The user closed the system's password dialog.
    Cancelled,
    /// The system cannot ask for the rights (why): the release page has to do.
    NoWay(String),
    /// The rights were refused or the installation failed (why).
    Failed(String),
}

/// The way to install a new version, if this program is the window of the Linux packages, a
/// package manager knows it, and there is a `pkexec`.
pub fn here() -> Option<Packages> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    way(&exe, Path::is_file).filter(|_| upgrade::by_package_manager())
}

/// The way for the window `exe` where the files `is_file` tells of are there.
fn way(exe: &Path, is_file: impl Fn(&Path) -> bool) -> Option<Packages> {
    let core = PathBuf::from(LINUX_PROGRAM);
    if !upgrade::is_program(&not_replaced(exe), WINDOW) || !is_file(&core) {
        return None;
    }
    let pkexec = PKEXEC.iter().map(PathBuf::from).find(|p| is_file(p))?;
    Some(Packages { pkexec, core, window: WINDOW.into() })
}

/// The path of the running program `exe` as it was started: Linux marks one whose file has been
/// replaced since (the packages were updated while it ran).
fn not_replaced(exe: &Path) -> PathBuf {
    match exe.to_str().and_then(|e| e.strip_suffix(" (deleted)")) {
        Some(e) => PathBuf::from(e),
        None => exe.to_path_buf(),
    }
}

impl Packages {
    /// The arguments of `pkexec` that install `version`: the core program and the version,
    /// nothing else. Without a dialog to ask in, `pkexec` is not to ask in the terminal the
    /// window was started from, where nobody looks.
    fn args(&self, version: &str) -> [std::ffi::OsString; 4] {
        [
            "--disable-internal-agent".into(),
            self.core.clone().into(),
            "--install-update".into(),
            version.into(),
        ]
    }

    /// The version of the packages installed now, which the program running may be older than.
    fn installed(&self) -> Option<String> {
        let out = paxon_base::quiet::command(&self.core).arg("--version").output().ok()?;
        version_of(&String::from_utf8_lossy(&out.stdout))
    }

    /// Whether the packages installed are of `version` or newer.
    fn has(&self, version: &str) -> bool {
        self.installed().is_some_and(|i| i == version || update::newer(&i, version).is_some())
    }

    /// Installs the release `version`, once the system has asked for the password; nothing to
    /// do if it is installed already. It blocks for minutes: call it off the window's thread.
    pub fn install(&self, version: &str) -> Result<(), Failure> {
        if !proto::upgrade::is_version(version) {
            return Err(Failure::Failed(format!("{version:?} is no version")));
        }
        if self.has(version) {
            return Ok(());
        }
        let failed = |e: std::io::Error| Failure::Failed(e.to_string());
        // (files, not pipes: the installation goes on if the window ends meanwhile, and would
        // break off at a pipe nobody reads)
        let file = |kind: &str| {
            tempname::create_new(&std::env::temp_dir(), |n| format!("paxon-update-{n:032x}.{kind}"))
                .map(|(path, file)| (tempname::TempFile::new(path), file))
                .map_err(failed)
        };
        let (said, out) = file("log")?;
        let (wrong, err) = file("err")?;
        let mut command = paxon_base::quiet::command(&self.pkexec);
        command
            .args(self.args(version))
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err));
        // (nor does Ctrl+C in the terminal of the window break it off)
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let status = command
            .status()
            .map_err(|e| Failure::NoWay(format!("{}: {e}", self.pkexec.display())))?;
        let text = |f: &tempname::TempFile| {
            String::from_utf8_lossy(&portable::fs::read(f.path()).unwrap_or_default()).into_owned()
        };
        let (said, wrong) = (text(&said), text(&wrong));
        log::info(format_args!("update to {version}: {status}\n{}\n{}", said.trim(), wrong.trim()));
        outcome(status.code(), &wrong)?;
        if self.has(version) {
            Ok(())
        } else {
            Err(Failure::Failed(format!("{} is not of version {version}", self.core.display())))
        }
    }
}

/// The version in what `--version` prints ([`version::print_version`]), with the platform or not.
fn version_of(text: &str) -> Option<String> {
    let version = text.lines().next()?.trim().strip_prefix("Paxon NT ")?;
    let version = version.split(' ').next()?;
    proto::upgrade::is_version(version).then(|| version.to_string())
}

/// How it went, by the exit code of `pkexec` and what was said on stderr. 126 and 127 are
/// `pkexec`'s own: the dialog dismissed; not authorized, or no way to ask. Others are those of
/// the core program.
fn outcome(code: Option<i32>, wrong: &str) -> Result<(), Failure> {
    let lines: Vec<&str> = wrong.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let reason = lines[lines.len().saturating_sub(REASON_LINES)..].join("\n");
    match code {
        Some(0) => Ok(()),
        Some(126) => Err(Failure::Cancelled),
        Some(127) if !wrong.contains("Not authorized") => Err(Failure::NoWay(reason)),
        _ if !reason.is_empty() => Err(Failure::Failed(reason)),
        Some(c) => Err(Failure::Failed(format!("paxon-core ended with {c}"))),
        None => Err(Failure::Failed("paxon-core was ended".into())),
    }
}

/// After the packages were updated and the window has left its core: the core of `settings`, if
/// it still runs in the old version, makes way for the new one. The core of the user's service
/// is restarted; another ends with its links kept, and the window started again starts it
/// ([`crate::aside`]).
pub fn renew_core(settings: &Path) {
    let Some(info) = lock::running(settings) else { return };
    if update::newer(&info.program, version::RELEASE).is_some()
        || paxon_system::service::restart_user_core(info.pid)
    {
        return;
    }
    if let Err(e) = crate::aside::step_aside(settings) {
        log::error(format_args!("the core for the update: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the window of the packages installs them, and only where the core of the packages
    /// and `pkexec` are.
    #[test]
    fn the_window_of_the_packages_only() {
        let all = |_: &Path| true;
        let found = way(Path::new("/usr/bin/paxon"), all).unwrap();
        assert_eq!(found.pkexec, Path::new("/usr/bin/pkexec"));
        assert_eq!(found.core, Path::new("/usr/bin/paxon-core"));
        assert_eq!(found.window, Path::new("/usr/bin/paxon"));
        // replaced while it runs
        assert_eq!(way(Path::new("/usr/bin/paxon (deleted)"), all), Some(found));
        // an AppImage, a tar.gz, another program of the packages
        for other in [
            "/tmp/.mount_PaxonX/usr/bin/paxon",
            "/home/u/Paxon-4.0.4048-linux-x86_64/paxon",
            "/usr/local/bin/paxon",
            "/usr/bin/paxon-core",
        ] {
            assert_eq!(way(Path::new(other), all), None, "{other}");
        }
        let without = |name: &'static str| move |p: &Path| !p.ends_with(name);
        assert_eq!(way(Path::new("/usr/bin/paxon"), without("pkexec")), None);
        assert_eq!(way(Path::new("/usr/bin/paxon"), without("paxon-core")), None);
        let bin = way(Path::new("/usr/bin/paxon"), |p| p != Path::new("/usr/bin/pkexec")).unwrap();
        assert_eq!(bin.pkexec, Path::new("/bin/pkexec"));
    }

    /// The core program gets the version and nothing else.
    #[test]
    fn only_the_version_is_passed() {
        let p = way(Path::new("/usr/bin/paxon"), |_| true).unwrap();
        assert_eq!(
            p.args("4.0.4049"),
            ["--disable-internal-agent", "/usr/bin/paxon-core", "--install-update", "4.0.4049"]
        );
    }

    #[test]
    fn what_is_no_version_is_not_asked_for() {
        // (programs that are not there: running them would be another failure)
        let p = Packages { pkexec: "/no".into(), core: "/no".into(), window: "/no".into() };
        for bad in ["", "4.0", "v4.0.4049", "4.0.4049 --config", "--help"] {
            let failure = p.install(bad).unwrap_err();
            assert_eq!(failure, Failure::Failed(format!("{bad:?} is no version")));
        }
        assert!(matches!(p.install("4.0.4049"), Err(Failure::NoWay(_))));
    }

    #[test]
    fn the_version_installed_is_read() {
        assert_eq!(version_of(&version::version_text()).as_deref(), Some(version::RELEASE));
        assert_eq!(version_of("Paxon NT 4.0.4059\n1996").as_deref(), Some("4.0.4059"));
        assert_eq!(version_of("Paxon NT 4.0\n"), None);
        assert_eq!(version_of(""), None);
    }

    #[test]
    fn how_it_went() {
        assert_eq!(outcome(Some(0), "W: a warning"), Ok(()));
        // the texts of pkexec.c
        assert_eq!(
            outcome(Some(126), "Error executing command as another user: Request dismissed\n"),
            Err(Failure::Cancelled)
        );
        let no_agent = "Error executing command as another user: No authentication agent found.";
        assert_eq!(outcome(Some(127), no_agent), Err(Failure::NoWay(no_agent.into())));
        let refused = "Error executing command as another user: Not authorized\n\n\
                       This incident has been reported.\n";
        let Err(Failure::Failed(e)) = outcome(Some(127), refused) else { panic!() };
        assert!(e.ends_with("Not authorized\nThis incident has been reported."), "{e}");
        // the package manager's reason stands above the helper's
        let locked = "E: Could not get lock /var/lib/dpkg/lock-frontend.\n\
                      Paxon NT 4.0.4049 not installed: /usr/bin/apt-get: exit status: 100\n";
        let Err(Failure::Failed(e)) = outcome(Some(1), locked) else { panic!() };
        assert!(e.starts_with("E: Could not get lock") && e.ends_with("100"), "{e}");
        let long = "line\n".repeat(50) + "the end";
        let Err(Failure::Failed(e)) = outcome(Some(1), &long) else { panic!() };
        assert_eq!((e.lines().count(), e.lines().last()), (REASON_LINES, Some("the end")));
        let Err(Failure::Failed(e)) = outcome(Some(3), "") else { panic!() };
        assert!(e.contains('3'), "{e}");
        assert!(matches!(outcome(None, ""), Err(Failure::Failed(_))));
    }

    /// Scripts in place of `pkexec` and the core program, in `dir`: the core tells the version
    /// in the file `version`, `pkexec` runs `body` with the arguments it got.
    #[cfg(unix)]
    fn scripts(dir: &Path, body: &str) -> Packages {
        use std::os::unix::fs::PermissionsExt;
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            portable::fs::write(&path, format!("#!/bin/sh\ncd '{}'\n{body}\n", dir.display()))
                .unwrap();
            portable::fs::set_permissions(&path, portable::fs::Permissions::from_mode(0o755))
                .unwrap();
            path
        };
        portable::fs::write(dir.join("version"), "4.0.4048").unwrap();
        Packages {
            pkexec: script("pkexec", body),
            core: script("paxon-core", "echo \"Paxon NT $(cat version)\""),
            window: dir.join("paxon"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_release_is_installed_once() {
        let dir = tempfile::tempdir().unwrap();
        let p = scripts(
            dir.path(),
            "printf '%s\\n' \"$@\" >> asked\necho installing\nprintf %s \"$4\" > version",
        );
        assert_eq!(p.install("4.0.4049"), Ok(()));
        let asked = || portable::fs::read_to_string(dir.path().join("asked")).unwrap();
        let want =
            format!("--disable-internal-agent\n{}\n--install-update\n4.0.4049\n", p.core.display());
        assert_eq!(asked(), want);
        // installed already (the user went on with the old window): nobody is asked again
        assert_eq!(p.install("4.0.4049"), Ok(()));
        assert_eq!(p.install("4.0.4048"), Ok(()));
        assert_eq!(asked(), want);
    }

    #[cfg(unix)]
    #[test]
    fn what_went_wrong_comes_back() {
        let failure = |body: &str| {
            let dir = tempfile::tempdir().unwrap();
            scripts(dir.path(), body).install("4.0.4049").unwrap_err()
        };
        assert_eq!(failure("exit 126"), Failure::Cancelled);
        assert_eq!(
            failure("echo 'No authentication agent found.' >&2; exit 127"),
            Failure::NoWay("No authentication agent found.".into())
        );
        assert_eq!(
            failure("echo 'on stdout'; echo 'no space left' >&2; exit 1"),
            Failure::Failed("no space left".into())
        );
        // said to have gone well, but the old version is still there
        assert!(matches!(failure("exit 0"), Failure::Failed(_)));
    }

    /// No core of the settings runs: nothing to do, and no note for a core to come back.
    #[test]
    fn without_a_core_nothing_makes_way() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        renew_core(&settings);
        assert!(!crate::aside::take_note(&settings));
    }
}
