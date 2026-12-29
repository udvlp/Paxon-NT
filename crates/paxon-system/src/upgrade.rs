//! The core updated from a client: a window on another computer, newer than the core, asks it
//! to install the release the window is of (an update request, [`proto::upgrade`]).
//!
//! The core installs nothing with its own rights. Where it runs as a service of the system,
//! it only names the version to a helper with the rights to install ([`Way::Helper`]):
//!
//! - Linux packages (deb, rpm, Arch): `paxon-core-update.path` watches [`LINUX_REQUEST`], in
//!   the data folder of the service; `paxon-core-update.service` (root) runs
//!   `paxon-core --apply-update` on it.
//! - Windows: the service [`paxon_base::paths::WINDOWS_HELPER`] (LocalSystem, started on demand; the
//!   core's account may start it) runs `paxon-core.exe --apply-update` on the file in the data
//!   folder of the system service.
//!
//! The helper takes nothing from the core but the version number: it downloads the packages
//! and the release's `SHA256SUMS.txt` from GitHub itself, into a folder only it may write to,
//! checks them and installs (dpkg/apt/dnf/zypper/pacman, or the Windows installer, `/S`), and
//! only a newer version than its own. The packages restart the service.
//!
//! A window installed from the Linux packages has the same done through `pkexec`
//! (the module `packages`, `paxon-core --install-update`, [`install_asked`]).
//!
//! `paxon-core --self-update` sends the core that runs on this computer the same request
//! ([`Helper`] tells how its helper does); where none runs, the program installs the release
//! over its own installation ([`install_here`]).
//!
//! An AppImage or the macOS app replace themselves ([`Way::Itself`], [`update::replace`]).
//! Run as the user's service, the core then ends with [`RESTART_CODE`] for systemd or launchd
//! to start it again; without a service it starts the new program itself ([`start_again`]).
//! Without a service and with a window of this computer that knows
//! `Event::UpdateProgram`, the server hands the request to that window instead ([`by_window`]): it
//! updates window and core together, as Help › Check for Updates does.
//!
//! A reason the core cannot is one of [`proto::upgrade::Reason`], which the window words.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use proto::upgrade::{Answer, MAX_VERSION, Reason, is_version};

use paxon_base::log;
use paxon_base::paths::{LINUX_PROGRAM, LINUX_REQUEST};
#[cfg(windows)]
use paxon_base::paths::{REQUEST_FILE, system_data};

/// The path unit of the Linux packages' helper.
pub const LINUX_HELPER_UNIT: &str = "/usr/lib/systemd/system/paxon-core-update.path";
/// The exit code of a core that replaced itself: its service starts it again.
pub const RESTART_CODE: u8 = 75;

static SERVICE: AtomicBool = AtomicBool::new(false);
static RESTART: AtomicBool = AtomicBool::new(false);

/// The version the core is replacing itself with, while it downloads (CC-35).
static UNDER_WAY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Notes the update to `version` as under way; the answer instead if one is already: two
/// downloads to the same file would spoil each other (CC-35).
fn begin(version: &str) -> Option<(Answer, String)> {
    let mut u = UNDER_WAY.lock().unwrap_or_else(|e| e.into_inner());
    match u.as_deref() {
        Some(v) if v == version => Some((Answer::Started, String::new())),
        Some(v) => Some((Answer::Failed, format!("the update to {v} is under way"))),
        None => {
            *u = Some(version.into());
            None
        }
    }
}

/// The update under way failed: another may begin.
fn failed() {
    *UNDER_WAY.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Tells whether the core runs as a service (`--service`): only then can it update itself.
pub fn set_service(service: bool) {
    SERVICE.store(service, Ordering::Relaxed);
}

/// Whether the core ended to be started again in a new version.
pub fn restarting() -> bool {
    RESTART.load(Ordering::Relaxed)
}

/// Whether the core runs as a service.
pub fn as_service() -> bool {
    SERVICE.load(Ordering::Relaxed)
}

/// Whether a request to update to `version` goes to a window of this computer: a newer
/// version, a core without a service, of an installation that replaces itself (the macOS app,
/// an AppImage), as the window's is.
pub fn by_window(version: &str) -> bool {
    !as_service()
        && update::newer(version, &update::current_version()).is_some()
        && matches!(
            update::install(),
            Some(update::Install::MacApp(_) | update::Install::AppImage(_))
        )
}

/// After the core replaced itself without a service: starts the new program with the
/// arguments of this one (the AppImage with `--core`), apart from this process. It takes the
/// locks once this one has let them go.
pub fn start_again() {
    let mut program = match std::env::current_exe() {
        Ok(p) => std::process::Command::new(p),
        Err(e) => {
            log::error(format_args!("the new core does not start: {e}"));
            return;
        }
    };
    if let Some(update::Install::AppImage(file)) = update::install() {
        program = std::process::Command::new(file);
        program.arg("--core");
    }
    program
        .args(std::env::args_os().skip(1))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut program, 0);
    match program.spawn() {
        Ok(child) => log::info(format_args!("the new core started (process {})", child.id())),
        Err(e) => log::error(format_args!("the new core does not start: {e}")),
    }
}

/// How the core can be updated where it runs.
#[derive(Debug)]
pub enum Way {
    /// By the helper: the request file it reads.
    Helper(PathBuf),
    /// By itself: replaced, then started again by its service or by itself.
    Itself(&'static update::Install),
}

/// How the core can be updated here, or why not.
pub fn way() -> Result<Way, String> {
    let service = SERVICE.load(Ordering::Relaxed);
    // the packages' helper for the packages' program only: an AppImage or a tar.gz on a
    // computer that has the packages too updates itself (CC-34)
    let packaged = std::env::current_exe().is_ok_and(|e| is_program(&e, LINUX_PROGRAM));
    if cfg!(target_os = "linux") && packaged && Path::new(LINUX_HELPER_UNIT).is_file() {
        let request = PathBuf::from(LINUX_REQUEST);
        if service && writable(request.parent().unwrap_or(Path::new("/"))) {
            return Ok(Way::Helper(request));
        }
        return Err(Reason::PackagesOnlyAsService.text().into());
    }
    #[cfg(windows)]
    if service
        && crate::service::windows::in_service()
        && matches!(update::install(), Some(update::Install::WindowsSetup))
    {
        if !crate::service::windows::helper_installed() {
            return Err(Reason::HelperMissing.text().into());
        }
        return Ok(Way::Helper(system_data().join(REQUEST_FILE)));
    }
    match update::install() {
        Some(install) if !matches!(install, update::Install::WindowsSetup) => {
            Ok(Way::Itself(install))
        }
        _ => Err(Reason::ByHand.text().into()),
    }
}

/// Whether `exe` is the program `packaged` of the Linux packages (`/usr/bin/paxon-core`,
/// `/usr/bin/paxon`), also through a link to it.
pub fn is_program(exe: &Path, packaged: &str) -> bool {
    let packaged = Path::new(packaged);
    exe == packaged || std::fs::canonicalize(packaged).is_ok_and(|p| p == exe)
}

/// Whether a package manager installed both programs, the window and the core.
pub fn by_package_manager() -> bool {
    #[cfg(windows)]
    return false;
    #[cfg(not(windows))]
    PackageManager::find().is_some_and(|m| m.has("paxon"))
}

/// Whether the core may create files in `dir`.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".paxon-update-probe");
    let ok = std::fs::File::create_new(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Answers the request of `by` to install `version`; `stop` ends the core (keeping its links)
/// once it has replaced itself.
pub fn start(version: &str, by: &str, stop: impl FnOnce() + Send + 'static) -> (Answer, String) {
    let current = update::current_version();
    if update::newer(version, &current).is_none() {
        return (Answer::NotNewer, proto::upgrade::runs(&current));
    }
    let way = match way() {
        Ok(w) => w,
        Err(e) => return (Answer::NoWay, e),
    };
    log::info(format_args!("{by} asks to update the core from {current} to {version} ({way:?})"));
    match way {
        Way::Helper(request) => match ask_helper(&request, version) {
            Ok(()) => (Answer::Started, String::new()),
            Err(e) => {
                log::error(format_args!("update to {version}: {e}"));
                (Answer::Failed, e)
            }
        },
        Way::Itself(install) => {
            if let Some(answer) = begin(version) {
                return answer;
            }
            let version = version.to_string();
            std::thread::spawn(move || {
                let done = update::download(install, &version, |_, _| {})
                    .and_then(|d| update::replace(install, &d));
                match done {
                    Ok(()) => {
                        log::info(format_args!("Paxon NT {version} in place: the core restarts"));
                        RESTART.store(true, Ordering::Relaxed);
                        stop();
                    }
                    Err(e) => {
                        log::error(format_args!("update to {version}: {e}"));
                        failed();
                    }
                }
            });
            (Answer::Started, String::new())
        }
    }
}

/// Writes the version into the helper's request file (whole or not at all) and wakes the
/// helper.
fn ask_helper(request: &Path, version: &str) -> Result<(), String> {
    let part = request.with_extension("part");
    std::fs::write(&part, version).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, request).map_err(|e| format!("{}: {e}", request.display()))?;
    #[cfg(windows)]
    crate::service::windows::start_helper()?;
    Ok(())
}

/// The helper (`paxon-core --apply-update FILE`, as root or LocalSystem): takes the version
/// out of the request file `file` and installs that release.
pub fn apply_request(file: &Path) -> Result<(), String> {
    install_newer(&take_request(file)?)
}

/// The version `paxon-core --install-update` takes for the newest release.
const LATEST: &str = "latest";

/// `paxon-core --install-update VERSION`, run as root by the window of the Linux packages
/// (the module `packages`) or by hand: installs that release over the packages this program is
/// of. `latest` is the newest one, which GitHub names; it may be the one installed.
pub fn install_asked(version: &str) -> Result<(), String> {
    if version != LATEST && !proto::upgrade::is_version(version) {
        return Err(format!("{version:?} is no version ({LATEST}: the newest)"));
    }
    let packaged = std::env::current_exe().is_ok_and(|e| is_program(&e, LINUX_PROGRAM));
    if !cfg!(target_os = "linux") || !packaged {
        return Err("--install-update is for the core of the Linux packages".into());
    }
    if !administrator() {
        return Err("--install-update needs administrator rights".into());
    }
    if version != LATEST {
        return install_newer(version);
    }
    let tag = update::fetch_latest().map_err(|e| format!("the newest release: {e}"))?;
    match update::newer(&tag, env!("CARGO_PKG_VERSION")) {
        Some(version) => install_newer(&version),
        None => {
            println!("Paxon NT {} is the newest release", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

/// Whether this program may install packages (root).
fn administrator() -> bool {
    #[cfg(unix)]
    // SAFETY: no arguments, no state
    return unsafe { libc::geteuid() } == 0;
    #[cfg(not(unix))]
    false
}

/// `paxon-core --self-update` without a core that does it: installs the release `version` over
/// the installation this program is of; what is to be told then.
pub fn install_here(version: &str) -> Result<String, String> {
    let current = update::current_version();
    if update::newer(version, &current).is_none() {
        return Ok(format!("Paxon NT {current} is installed already"));
    }
    if cfg!(target_os = "linux")
        && std::env::current_exe().is_ok_and(|e| is_program(&e, LINUX_PROGRAM))
    {
        if !administrator() {
            return Err(format!(
                "Paxon NT {version} is there, but without the system's service only root may \
                 install the packages: sudo paxon-core --self-update"
            ));
        }
        return install_newer(version).map(|()| String::new());
    }
    let Some(install) = update::install() else {
        return Err(format!(
            "Paxon NT {version} is there, but this installation is updated by hand: {}",
            update::release_url(version)
        ));
    };
    let failed = |e: String| format!("Paxon NT {version} not installed: {e}");
    note(&format!("downloading Paxon NT {version} (installed: {current})"));
    let got = update::download(install, version, |_, _| {}).map_err(failed)?;
    update::install_alone(install, &got).map_err(failed)?;
    Ok(match install {
        update::Install::WindowsSetup => {
            format!("the setup of Paxon NT {version} installs it now; Paxon has to be closed")
        }
        _ => format!("Paxon NT {version} installed"),
    })
}

/// The helper of the Linux packages as the service manager sees it, for the one who asked for
/// an update: the core cannot tell that the helper failed.
pub struct Helper {
    /// When it last ended, before the request.
    ended: String,
}

impl Helper {
    /// Before the request.
    pub fn now() -> Helper {
        Helper { ended: helper_state().1 }
    }

    /// Whether it has failed since.
    pub fn failed(&self) -> bool {
        let (failed, ended) = helper_state();
        failed && ended != self.ended
    }
}

/// Whether the helper's last run failed, and when it ended; elsewhere nothing.
fn helper_state() -> (bool, String) {
    #[cfg(target_os = "linux")]
    if let Some(text) = output(
        "systemctl",
        &[
            "show",
            crate::service::UPDATE_SERVICE_UNIT,
            "--property=ActiveState,InactiveEnterTimestampMonotonic",
        ],
    ) {
        return parse_state(&text);
    }
    (false, String::new())
}

/// The properties `systemctl show` prints.
#[cfg(any(target_os = "linux", test))]
fn parse_state(text: &str) -> (bool, String) {
    let value = |name: &str| {
        text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default()
    };
    (value("ActiveState") == "failed", value("InactiveEnterTimestampMonotonic").to_string())
}

/// Installs the release `version` if it is newer than this program.
fn install_newer(version: &str) -> Result<(), String> {
    let current = env!("CARGO_PKG_VERSION");
    if update::newer(version, current).is_none() {
        return Err(format!("{version} asked for, {current} installed: nothing to do"));
    }
    note(&format!("installing Paxon NT {version} (installed: {current})"));
    match install_release(version) {
        Ok(said) => {
            note(&said);
            Ok(())
        }
        Err(e) => {
            let e = format!("Paxon NT {version} not installed: {e}");
            // (elsewhere told on stderr by the program)
            #[cfg(windows)]
            note(&e);
            Err(e)
        }
    }
}

/// The version in the request file, which is removed: a plain file of at most
/// [`MAX_VERSION`] bytes (no link), holding `MAJOR.MINOR.BUILD`.
fn take_request(file: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let opened = options.open(file);
    // (before it is removed: the count of its names)
    let meta = opened.as_ref().ok().map(std::fs::File::metadata);
    // (the link, not what it points at)
    let _ = std::fs::remove_file(file);
    let f = opened.map_err(|e| format!("{}: {e}", file.display()))?;
    let meta = meta.ok_or("no file")?.map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let single = {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() == 1
    };
    #[cfg(not(unix))]
    let single = true;
    if !meta.is_file() || !single || meta.len() > MAX_VERSION as u64 {
        return Err(format!("{}: no request", file.display()));
    }
    let mut text = String::new();
    f.take(MAX_VERSION as u64).read_to_string(&mut text).map_err(|e| e.to_string())?;
    let version = text.trim().to_string();
    if is_version(&version) { Ok(version) } else { Err(format!("{version:?} is no version")) }
}

/// What the helper does, for the journal (stdout: stderr is for what went wrong, which the
/// window tells, the module `packages`) and on Windows for its log beside the program
/// (`update.log`, where only administrators write).
fn note(line: &str) {
    use std::io::Write;
    // (not `println!`, which panics where nobody reads)
    let _ = writeln!(std::io::stdout(), "{line}");
    #[cfg(windows)]
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
    {
        let stamp = jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%Y-%m-%d %H:%M:%S");
        if let Ok(mut f) =
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join("update.log"))
        {
            let _ = writeln!(f, "{stamp} {line}");
        }
    }
}

/// A folder for the downloads that only the helper may write to, emptied.
fn download_dir() -> Result<PathBuf, String> {
    let dir = if cfg!(windows) {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        exe.parent().ok_or("no folder of the program")?.join("update")
    } else {
        PathBuf::from("/var/cache/paxon-core-update")
    };
    let _ = std::fs::remove_dir_all(&dir);
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Installs the release `version`; what is to be noted then.
#[cfg(windows)]
fn install_release(version: &str) -> Result<String, String> {
    let name = update::Install::WindowsSetup.asset(version);
    let dir = download_dir()?;
    let got = update::download_files(version, std::slice::from_ref(&name), &dir)?;
    let setup = &got[0];
    let held = setup.hold()?;
    // run as LocalSystem only if signed by the publisher of this helper (K-5)
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    update::check_setup(&setup.file, &own)?;
    // the installer stops this helper and the core, replaces both and starts the core again
    let started = std::process::Command::new(&setup.file).arg("/S").spawn();
    drop(held);
    let mut child = started.map_err(|e| format!("{}: {e}", setup.file.display()))?;
    // waited for: a setup that gives up (Paxon still open) says so (CC-26)
    match wait_for_setup(&mut child, crate::session::ending)? {
        true => Ok(format!("Paxon NT {version} installed")),
        false => Ok(format!("the setup of Paxon NT {version} installs it and stops this helper")),
    }
}

/// Waits until the setup `child` has ended (true) or this helper is to end (false: the setup
/// stops it before it installs); a setup ending with an error is one.
#[cfg(windows)]
fn wait_for_setup(
    child: &mut std::process::Child,
    ending: impl Fn() -> bool,
) -> Result<bool, String> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(true),
            // 2: the setup waited in vain for the end of a running Paxon
            Ok(Some(status)) => return Err(format!("the setup ended with {status}")),
            Ok(None) if ending() => return Ok(false),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(250)),
            Err(e) => return Err(format!("the setup: {e}")),
        }
    }
}

/// Held while the packages are downloaded and installed: the helper of the system service and
/// one or more windows would spoil each other's downloads.
#[cfg(not(windows))]
const INSTALLING: &str = "/var/cache/paxon-core-update.lock";

/// Takes the lock file `path`; Err: another holds it.
#[cfg(not(windows))]
fn only_one(path: &Path) -> Result<std::fs::File, String> {
    let shown = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut options = std::fs::OpenOptions::new();
    let file = options.create(true).truncate(false).write(true).open(path).map_err(shown)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err("an update is under way".into()),
        Err(std::fs::TryLockError::Error(e)) => Err(shown(e)),
    }
}

#[cfg(not(windows))]
fn install_release(version: &str) -> Result<String, String> {
    let _only = only_one(Path::new(INSTALLING))?;
    let manager = PackageManager::find().ok_or("paxon-core is installed by no package manager")?;
    let mut names = vec![manager.asset("paxon-core", version)?];
    // the window goes with the core: it needs the core of its version (the .deb: at least)
    if manager.has("paxon") {
        names.push(manager.asset("paxon", version)?);
    }
    let dir = download_dir()?;
    let got = update::download_files(version, &names, &dir)?;
    let held = got.iter().map(update::Download::hold).collect::<Result<Vec<_>, _>>()?;
    let files: Vec<&Path> = got.iter().map(|d| d.file.as_path()).collect();
    let done = manager.install(&files);
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
    done.map(|()| format!("Paxon NT {version} installed"))
}

/// The package manager that installed the core.
#[cfg(not(windows))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageManager {
    Deb,
    Rpm,
    Pacman,
}

#[cfg(not(windows))]
impl PackageManager {
    fn find() -> Option<PackageManager> {
        [PackageManager::Deb, PackageManager::Rpm, PackageManager::Pacman]
            .into_iter()
            .find(|m| m.has("paxon-core"))
    }

    /// Whether the package `name` is installed.
    fn has(self, name: &str) -> bool {
        match self {
            PackageManager::Deb => output("dpkg-query", &["-W", "-f=${Status}", name])
                .is_some_and(|s| s.contains("install ok installed")),
            PackageManager::Rpm => output("rpm", &["-q", name]).is_some(),
            PackageManager::Pacman => output("pacman", &["-Q", name]).is_some(),
        }
    }

    /// The file of the package `name` in the release, as `packaging/linux/build.sh` names it.
    fn asset(self, name: &str, version: &str) -> Result<String, String> {
        let arch = std::env::consts::ARCH;
        Ok(match self {
            PackageManager::Deb => {
                let deb =
                    output("dpkg", &["--print-architecture"]).ok_or("no dpkg architecture")?;
                format!("{name}_{version}_{}.deb", deb.trim())
            }
            PackageManager::Rpm => format!("{name}-{version}-1.{arch}.rpm"),
            PackageManager::Pacman => format!("{name}-{version}-1-{arch}.pkg.tar.zst"),
        })
    }

    fn install(self, files: &[&Path]) -> Result<(), String> {
        let found = |tool: &str| {
            ["/usr/bin", "/usr/sbin", "/bin", "/sbin"]
                .iter()
                .map(|d| Path::new(d).join(tool))
                .find(|p| p.is_file())
        };
        let (tool, args): (PathBuf, &[&str]) = match self {
            PackageManager::Deb => match (found("apt-get"), found("dpkg")) {
                (Some(apt), dpkg) => {
                    // without apt where it has nothing to add: on a Raspberry Pi 2 it takes
                    // 13 s to read its lists and run its hooks
                    if let Some(dpkg) = dpkg.filter(|_| needs_as_before(files)) {
                        // the core alone has only man-db index its pages anew, which takes long
                        // there too: that waits for the next run of apt or dpkg; the menu
                        // entry and the icons of the window do not
                        let args: &[&str] =
                            if files.len() == 1 { &["--no-triggers", "-i"] } else { &["-i"] };
                        match run(&dpkg, args, files) {
                            Ok(()) => return Ok(()),
                            Err(e) => note(&format!("{e}; apt-get tries")),
                        }
                    }
                    (apt, &["install", "-y", "--no-install-recommends"])
                }
                (None, dpkg) => (dpkg.ok_or("no dpkg")?, &["-i"]),
            },
            PackageManager::Rpm => match (found("dnf"), found("zypper")) {
                (Some(dnf), _) => (dnf, &["install", "-y"]),
                (None, Some(z)) => (z, &["--non-interactive", "install", "--allow-unsigned-rpm"]),
                (None, None) => (found("rpm").ok_or("no rpm")?, &["-U"]),
            },
            PackageManager::Pacman => (found("pacman").ok_or("no pacman")?, &["-U", "--noconfirm"]),
        };
        run(&tool, args, files)
    }
}

/// Has the package manager `tool` install `files`.
#[cfg(not(windows))]
fn run(tool: &Path, args: &[&str], files: &[&Path]) -> Result<(), String> {
    note(&format!("{} {} {files:?}", tool.display(), args.join(" ")));
    let status = std::process::Command::new(tool)
        .args(args)
        .args(files)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .map_err(|e| format!("{}: {e}", tool.display()))?;
    if status.success() { Ok(()) } else { Err(format!("{}: {status}", tool.display())) }
}

/// What a .deb says about other packages: all that apt could have to see to.
#[cfg(any(not(windows), test))]
const RELATIONS: [&str; 4] = ["Pre-Depends", "Depends", "Conflicts", "Breaks"];

/// Whether the .debs `files` need of other packages what the installed ones of their names
/// need, which is there: then dpkg can install them without apt.
#[cfg(not(windows))]
fn needs_as_before(files: &[&Path]) -> bool {
    let new: Option<Vec<String>> = files
        .iter()
        .map(|f| {
            let mut args = vec!["-f", f.to_str()?, "Package"];
            args.extend(RELATIONS);
            output("dpkg-deb", &args)
        })
        .collect();
    let Some(new) = new else { return false };
    let names: Vec<&str> = new.iter().filter_map(|t| field(t, "Package")).collect();
    let format: String = RELATIONS.iter().map(|r| format!("{r}: ${{{r}}}\n")).collect();
    names.len() == new.len()
        && new.iter().zip(&names).all(|(new, name)| {
            output("dpkg-query", &["-W", &format!("-f={format}"), name])
                .is_some_and(|old| same_relations(&old, new, &names))
        })
}

/// The value of `name` in control fields, one per line.
#[cfg(any(not(windows), test))]
fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
}

/// Whether the control fields `old` and `new` name the same [`RELATIONS`], but for those to
/// the packages `together`, which are installed at once. A field over several lines, which our
/// packages do not have, counts as another.
#[cfg(any(not(windows), test))]
fn same_relations(old: &str, new: &str, together: &[&str]) -> bool {
    let of = |text: &str, relation: &str| -> Vec<String> {
        let others = |r: &&str| {
            let name = r.split([' ', '(', ':']).next().unwrap_or_default();
            !name.is_empty() && !(together.contains(&name) && !r.contains('|'))
        };
        let value = field(text, relation).unwrap_or_default();
        value.split(',').map(str::trim).filter(others).map(String::from).collect()
    };
    let folded = |text: &str| text.lines().any(|l| l.starts_with([' ', '\t']));
    !folded(old) && !folded(new) && RELATIONS.iter().all(|r| of(old, r) == of(new, r))
}

/// What `program` prints, if it ends without error.
#[cfg(not(windows))]
fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    /// A second request while the core replaces itself starts no second download (CC-35).
    #[test]
    fn one_update_at_a_time() {
        use proto::upgrade::Answer;
        assert_eq!(super::begin("4.0.5000"), None);
        assert_eq!(super::begin("4.0.5000"), Some((Answer::Started, String::new())));
        assert!(matches!(super::begin("4.0.5001"), Some((Answer::Failed, _))));
        super::failed();
        assert_eq!(super::begin("4.0.5001"), None);
        super::failed();
    }

    /// Only the packages' program is updated through the packages (CC-34).
    #[test]
    fn only_the_packages_program_goes_through_the_packages() {
        use std::path::Path;
        let packaged = |exe: &str| super::is_program(Path::new(exe), LINUX_PROGRAM);
        assert!(packaged("/usr/bin/paxon-core"));
        assert!(!packaged("/opt/paxon/paxon-core"));
        assert!(!packaged("/tmp/.mount_PaxonX/usr/bin/paxon-core"));
    }

    /// `--install-update` of a program that is not the packages' (the tests) installs nothing,
    /// nor does what is no version.
    #[test]
    fn only_the_packages_program_installs_for_the_window() {
        let e = super::install_asked("99.0.1; id").unwrap_err();
        assert!(e.contains("no version"), "{e}");
        let e = super::install_asked("99.0.1").unwrap_err();
        assert!(e.contains("Linux packages"), "{e}");
    }

    /// `--self-update` without a core: nothing to do for the version there is; an installation
    /// that cannot replace itself (the tests) names the page of the release.
    #[test]
    fn without_a_core_the_program_updates_itself_or_says_where() {
        let done = super::install_here(&update::current_version()).unwrap();
        assert!(done.contains("installed already"), "{done}");
        let e = super::install_here("99.0.1").unwrap_err();
        assert!(e.contains("releases/tag/v99.0.1"), "{e}");
    }

    /// dpkg installs without apt only what needs nothing new.
    #[test]
    fn needs_are_compared_but_for_the_packages_themselves() {
        let same = |old: &str, new: &str| super::same_relations(old, new, &["paxon-core", "paxon"]);
        let old = "Pre-Depends: \nDepends: paxon-core (>= 4.0.4064), libc6 (>= 2.39), \
                   libx11-6 | libwayland-client0\nConflicts: \nBreaks: \n";
        let new = "Package: paxon\nDepends: paxon-core (>= 4.0.4065), libc6 (>= 2.39), \
                   libx11-6 | libwayland-client0\n";
        assert!(same(old, new));
        assert!(!same(old, &new.replace("2.39", "2.41")));
        assert!(!same(old, &new.replace("libc6 (>= 2.39)", "libc6 (>= 2.39), libudev1")));
        assert!(!same(old, &format!("{new}Pre-Depends: dpkg (>= 1.22)\n")));
        assert!(!same(old, &format!("{new}Breaks: direwolf\n")));
        assert!(!same(old, &format!("{new} , libudev1\n")));
        // a package that is not installed along is one to see to
        assert!(!super::same_relations("Depends: \n", "Depends: paxon\n", &["paxon-core"]));
    }

    #[test]
    fn the_state_of_the_helper_is_read() {
        let of = super::parse_state;
        let failed = "ActiveState=failed\nInactiveEnterTimestampMonotonic=71\n";
        assert_eq!(of(failed), (true, "71".into()));
        let never = "ActiveState=inactive\nInactiveEnterTimestampMonotonic=0\n";
        assert_eq!(of(never), (false, "0".into()));
        assert_eq!(of(""), (false, String::new()));
    }

    #[cfg(not(windows))]
    #[test]
    fn one_installation_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("lock");
        let first = super::only_one(&lock).unwrap();
        assert_eq!(super::only_one(&lock).unwrap_err(), "an update is under way");
        drop(first);
        super::only_one(&lock).unwrap();
    }

    /// The helper waits for the setup and tells how it ended; stopped by the setup, it ends
    /// without waiting (CC-26).
    #[cfg(windows)]
    #[test]
    fn the_helper_waits_for_the_setup() {
        let cmd = |code: &str| {
            std::process::Command::new("cmd.exe").args(["/c", "exit", code]).spawn().unwrap()
        };
        assert_eq!(super::wait_for_setup(&mut cmd("0"), || false), Ok(true));
        let failed = super::wait_for_setup(&mut cmd("2"), || false).unwrap_err();
        assert!(failed.contains('2'), "{failed}");
        let mut long = std::process::Command::new("cmd.exe")
            .args(["/c", "ping", "-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert_eq!(super::wait_for_setup(&mut long, || true), Ok(false));
        let _ = long.kill();
        let _ = long.wait();
    }

    use super::*;

    #[test]
    fn a_request_holds_a_version_and_is_taken_away() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(paxon_base::paths::REQUEST_FILE);
        std::fs::write(&file, "4.0.4040\n").unwrap();
        assert_eq!(take_request(&file).unwrap(), "4.0.4040");
        assert!(!file.exists());
        for bad in ["4.0", "4.0.4040; rm -rf /", "4.0.4040.4040.4040.4040.4040.4040.1"] {
            std::fs::write(&file, bad).unwrap();
            assert!(take_request(&file).is_err(), "{bad}");
            assert!(!file.exists());
        }
        assert!(take_request(&file).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_no_request() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("secret");
        std::fs::write(&target, "4.0.4040").unwrap();
        let file = dir.path().join(paxon_base::paths::REQUEST_FILE);
        std::os::unix::fs::symlink(&target, &file).unwrap();
        assert!(take_request(&file).is_err());
        assert!(!file.exists() && target.exists());
        std::fs::hard_link(&target, &file).unwrap();
        assert!(take_request(&file).is_err());
        assert!(target.exists());
    }

    #[test]
    fn an_older_or_the_same_version_is_not_installed() {
        let current = update::current_version();
        let (answer, why) = start(&current, "laptop", || {});
        assert_eq!(answer, Answer::NotNewer, "{why}");
        let (answer, _) = start("1.0.1", "laptop", || {});
        assert_eq!(answer, Answer::NotNewer);
    }

    /// The reason a window words names the helper's service.
    #[test]
    fn the_missing_helper_is_named() {
        assert!(Reason::HelperMissing.text().contains(paxon_base::paths::WINDOWS_HELPER));
    }

    /// Not as a service and not an installation that replaces itself (the tests): by hand.
    #[test]
    fn not_as_a_service_no_way() {
        set_service(false);
        if !(cfg!(target_os = "linux") && Path::new(LINUX_HELPER_UNIT).is_file()) {
            assert!(way().is_err());
        }
        let (answer, why) = start("99.0.1", "laptop", || {});
        assert_eq!(answer, Answer::NoWay, "{why}");
    }
}
