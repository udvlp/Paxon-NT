//! The check for a newer release of Paxon NT on GitHub, the download of its package and its
//! installation, without any user interface (the program asks, shows and quits; see
//! `paxon::updates`).
//!
//! - The check asks GitHub's API for the latest release; the request names Paxon NT and its
//!   version (`User-Agent: Paxon-NT/<version>`) and nothing else. The program runs it only with
//!   the user's consent, at the start and every hour ([`INTERVAL`]), or when asked to in the
//!   Help menu.
//! - Where Paxon NT can replace itself ([`Install`]: the Windows installer, an AppImage, the
//!   macOS app), the release's package and its `SHA256SUMS.txt` are downloaded from the same
//!   release, the package is checked against it and installed once the program has quit. The
//!   checksums come from the release itself: they catch a damaged download, not a release
//!   published by someone else (the Windows installer and the macOS app are code-signed on top).
//!   Each of these packages holds both programs, the window `paxon` and the core `paxon-core`,
//!   so that one update replaces both: the installer stops the core's service or waits for the
//!   core the window started, an AppImage and the app are replaced as a whole.
//! - The Linux packages are installed by the package manager, which `paxon-core` runs with the
//!   rights for it (`paxon_link::packages`, `paxon_system::upgrade`, over [`download_files`]).
//! - Elsewhere (zip, tar.gz, a folder Paxon NT may not write to) the release page has to do.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

#[cfg(windows)]
mod signature;
#[cfg(windows)]
pub use signature::{check_setup, signer};

/// Whether the installer `setup` may run (K-5): on Windows its signature is checked; elsewhere
/// there is no Windows installer.
#[cfg(not(windows))]
pub fn check_setup(_setup: &Path, _own: &Path) -> Result<(), String> {
    Ok(())
}

const LATEST: &str = "https://api.github.com/repos/udvlp/Paxon-NT/releases/latest";
const RELEASES: &str = "https://github.com/udvlp/Paxon-NT/releases";
/// How long an automatic check waits after the last one: Paxon NT often runs for days, and
/// GitHub answers 60 requests an hour from one address without an account.
pub const INTERVAL: Duration = Duration::from_secs(60 * 60);

/// The version running, MAJOR.MINOR.BUILD. Debug builds take `PAXON_PRETEND_VERSION` instead,
/// if set, to try the update out.
pub fn current_version() -> String {
    let pretend = std::env::var("PAXON_PRETEND_VERSION").ok().filter(|v| !v.is_empty());
    match pretend {
        Some(version) if cfg!(debug_assertions) => version,
        _ => env!("CARGO_PKG_VERSION").to_owned(),
    }
}

/// The page of the release of `version`; an empty `version`, the newest release.
pub fn release_url(version: &str) -> String {
    if version.is_empty() {
        return format!("{RELEASES}/latest");
    }
    format!("{RELEASES}/tag/v{version}")
}

/// The file `name` attached to the release of `version`.
fn download_url(version: &str, name: &str) -> String {
    format!("{RELEASES}/download/v{version}/{name}")
}

/// MAJOR.MINOR.BUILD of `v4.0.4012` or `4.0.4012`; anything else (a pre-release with a
/// suffix, a tag that is no version) gives `None`.
fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u32>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// The version tagged `tag` (`v4.0.4012` or `4.0.4012`) as MAJOR.MINOR.BUILD, if it is newer
/// than `current`.
pub fn newer(tag: &str, current: &str) -> Option<String> {
    let (version, current) = (parse_version(tag)?, parse_version(current)?);
    (version > current).then(|| format!("{}.{}.{}", version.0, version.1, version.2))
}

/// An HTTPS client that gives up after `timeout` in all.
fn agent(timeout: Option<Duration>) -> ureq::Agent {
    // ureq leaves the choice of rustls' cryptography to the program.
    static PROVIDER: Once = Once::new();
    PROVIDER.call_once(|| {
        // ring needs no C toolchain beyond the one the workspace needs anyway (aws-lc-rs needs
        // CMake and NASM).
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .timeout_global(timeout)
        .timeout_connect(Some(Duration::from_secs(10)))
        .tls_config(tls)
        .build()
        .into()
}

/// A GET request that names Paxon NT and its version, and nothing else.
fn request(agent: &ureq::Agent, url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    agent.get(url).header("User-Agent", format!("Paxon-NT/{}", env!("CARGO_PKG_VERSION")))
}

fn get(agent: &ureq::Agent, url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    request(agent, url).call().map_err(|e| e.to_string())
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    get(agent, url)?.body_mut().read_to_string().map_err(|e| e.to_string())
}

/// Asks GitHub for the tag of the latest release. It blocks for up to 10 seconds: call it off
/// the window's thread.
pub fn fetch_latest() -> Result<String, String> {
    let agent = agent(Some(Duration::from_secs(10)));
    let mut response = request(&agent, LATEST)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let body = response.body_mut().read_to_string().map_err(|e| e.to_string())?;
    tag_of(&body)
}

/// The `tag_name` of GitHub's answer about a release.
fn tag_of(json: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    value
        .get("tag_name")
        .and_then(|t| t.as_str())
        .map(str::to_owned)
        .ok_or_else(|| "no tag_name".to_owned())
}

/// Seconds since the Unix epoch, for the time of the last check.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// How Paxon NT was installed, where it can install a new release itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// By the Windows installer (for all users, in Program Files).
    WindowsSetup,
    /// As an AppImage: the file.
    AppImage(PathBuf),
    /// As the macOS app: the bundle, `…/Paxon.app`.
    MacApp(PathBuf),
}

/// How the running program was installed, if it can update itself; looked up once.
pub fn install() -> Option<&'static Install> {
    static INSTALL: OnceLock<Option<Install>> = OnceLock::new();
    INSTALL.get_or_init(Install::detect).as_ref()
}

impl Install {
    fn detect() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        let install = if cfg!(windows) {
            // The installer leaves its uninstaller beside the program.
            if !exe.parent()?.join("Uninstall.exe").is_file() {
                return None;
            }
            Install::WindowsSetup
        } else if cfg!(target_os = "macos") {
            Install::MacApp(bundle_of(&exe)?)
        } else {
            // Set by the AppImage's runtime to the file it runs from, and `APPDIR` to where it
            // is mounted. Child processes inherit both: a tar.gz build started from another
            // AppImage's terminal would replace that program, so the running program has to
            // lie in the mount.
            let appdir = PathBuf::from(std::env::var_os("APPDIR")?);
            if !exe.starts_with(&appdir) {
                return None;
            }
            Install::AppImage(PathBuf::from(std::env::var_os("APPIMAGE")?))
        };
        install.writable().then_some(install)
    }

    /// Whether the program may replace itself where it is. The Windows installer asks for the
    /// rights it needs itself.
    fn writable(&self) -> bool {
        let dir = match self {
            Install::WindowsSetup => return true,
            Install::AppImage(file) | Install::MacApp(file) => file.parent(),
        };
        let Some(dir) = dir else { return false };
        let probe = dir.join(".paxon-update-probe");
        let ok = fs::File::create_new(&probe).is_ok();
        let _ = fs::remove_file(&probe);
        ok
    }

    /// The name of the package of `version` for this kind of installation, as the release
    /// workflow names it.
    pub fn asset(&self, version: &str) -> String {
        match self {
            // the 32-bit build is the one for Windows 7
            Install::WindowsSetup if cfg!(all(windows, target_arch = "x86")) => {
                format!("Paxon-{version}-windows7-x86-setup.exe")
            }
            Install::WindowsSetup => format!("Paxon-{version}-windows-x64-setup.exe"),
            Install::AppImage(_) => {
                format!("Paxon-{version}-{}.AppImage", std::env::consts::ARCH)
            }
            Install::MacApp(_) => format!("Paxon-{version}-macos-universal.dmg"),
        }
    }

    /// Where the package goes: beside an AppImage, so that it can replace it by renaming, else
    /// into a folder of the system's temporary files.
    fn download_dir(&self) -> Option<PathBuf> {
        match self {
            Install::AppImage(file) => file.parent().map(Path::to_path_buf),
            _ => Some(std::env::temp_dir().join("Paxon-update")),
        }
    }
}

/// The app bundle the program `exe` belongs to: `X.app` of `X.app/Contents/MacOS/exe`.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let bundle = exe.parent()?.parent()?.parent()?;
    let is_app = bundle.extension().is_some_and(|e| e == "app");
    let in_contents = exe.parent()?.ends_with("Contents/MacOS");
    (is_app && in_contents).then(|| bundle.to_path_buf())
}

/// The checksum `SHA256SUMS.txt` lists for the file `name`, in lowercase hex.
fn checksum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        // sha256sum marks files it read in binary mode with a `*`.
        let file = file.trim_start().trim_start_matches('*');
        (file == name).then(|| hash.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 checksum of the file at `path`, in lowercase hex.
fn sha256_of(path: &Path) -> std::io::Result<String> {
    sha256_read(&mut fs::File::open(path)?)
}

/// The SHA-256 checksum of what `file` holds from where it stands, in lowercase hex.
fn sha256_read(file: &mut impl Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            n => hasher.update(&buffer[..n]),
        }
    }
    Ok(hex(&hasher.finalize()))
}

/// A package downloaded and checked, with the checksum it has to keep until it is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub file: PathBuf,
    sha256: String,
}

/// Downloads the package of `version` for `install` and checks it against the release's
/// checksums, reporting the bytes so far and in all as they come. A package downloaded and
/// checked before is taken again. It blocks for minutes at most: call it off the window's
/// thread.
pub fn download(
    install: &Install,
    version: &str,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<Download, String> {
    let name = install.asset(version);
    let dir = install.download_dir().ok_or("no folder for the download")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let agent = agent(Some(Duration::from_secs(30 * 60)));
    let sums = get_text(&agent, &download_url(version, "SHA256SUMS.txt"))?;
    let expected = checksum_of(&sums, &name).ok_or("the release lists no checksum for it")?;
    let file = fetch(&agent, version, &name, &dir, &expected, progress)?;
    Ok(Download { file, sha256: expected })
}

/// The files `names` of the release of `version`, downloaded into `dir` (which has to exist)
/// and each checked against the release's `SHA256SUMS.txt`; for the core's update helper,
/// which installs packages. It blocks for minutes at most.
pub fn download_files(
    version: &str,
    names: &[String],
    dir: &Path,
) -> Result<Vec<Download>, String> {
    let agent = agent(Some(Duration::from_secs(30 * 60)));
    let sums = get_text(&agent, &download_url(version, "SHA256SUMS.txt"))?;
    names
        .iter()
        .map(|name| {
            let expected = checksum_of(&sums, name)
                .ok_or_else(|| format!("the release lists no checksum for {name}"))?;
            let file = fetch(&agent, version, name, dir, &expected, |_, _| {})?;
            Ok(Download { file, sha256: expected })
        })
        .collect()
}

impl Download {
    /// The package, opened so that (on Windows) nothing can change it while the handle is
    /// open, after one more check of its checksum.
    pub fn hold(&self) -> Result<fs::File, String> {
        let mut held = open_locked(&self.file).map_err(|e| e.to_string())?;
        if sha256_read(&mut held).map_err(|e| e.to_string())? != self.sha256 {
            return Err("the package changed after it was downloaded".into());
        }
        Ok(held)
    }
}

/// Puts the downloaded package in place of the running program without starting it again:
/// for the core, which ends afterwards and is started again by its service manager. An
/// AppImage takes the old one's place under the old name (the service names that file); the
/// macOS app is replaced from the disk image right away. Not for the Windows installer.
pub fn replace(install: &Install, download: &Download) -> Result<(), String> {
    let held = download.hold()?;
    let done = match install {
        Install::WindowsSetup => Err("the Windows installer installs, it does not replace".into()),
        Install::AppImage(old) => fs::rename(&download.file, old).map_err(|e| e.to_string()),
        Install::MacApp(bundle) => {
            let script = download.file.with_file_name("apply.sh");
            fs::write(&script, MAC_SCRIPT).map_err(|e| e.to_string())?;
            let status = std::process::Command::new("/bin/sh")
                .arg(&script)
                .arg("")
                .arg(&download.file)
                .arg(bundle)
                .env("PAXON_NO_OPEN", "1")
                .status()
                .map_err(|e| e.to_string())?;
            if status.success() { Ok(()) } else { Err(format!("the update script: {status}")) }
        }
    };
    drop(held);
    done
}

/// Installs the downloaded package where no Paxon runs, without starting it afterwards (the
/// core's command line): as [`replace`], and on Windows by the silent installer, its signature
/// checked, after Windows asked for administrator rights. The installer waits up to a minute
/// for this program to end.
pub fn install_alone(install: &Install, download: &Download) -> Result<(), String> {
    if *install != Install::WindowsSetup {
        return replace(install, download);
    }
    let held = download.hold()?;
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    check_setup(&download.file, &own)?;
    let started = run_elevated(&download.file, "/S");
    drop(held);
    started
}

/// The package `name` in `dir`, downloaded unless it is there with the checksum `expected`.
fn fetch(
    agent: &ureq::Agent,
    version: &str,
    name: &str,
    dir: &Path,
    expected: &str,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let file = dir.join(name);
    if file.is_file() && sha256_of(&file).is_ok_and(|hash| hash == expected) {
        return Ok(file);
    }
    let part = dir.join(format!("{name}.part"));
    let mut response = get(agent, &download_url(version, name))?;
    let total = response.body().content_length();
    let mut reader = response.body_mut().as_reader();
    let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut done = 0;
    let copied = loop {
        let n = match reader.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(n) => n,
            Err(e) => break Err(e.to_string()),
        };
        hasher.update(&buffer[..n]);
        if let Err(e) = out.write_all(&buffer[..n]) {
            break Err(e.to_string());
        }
        done += n as u64;
        progress(done, total);
    };
    drop(out);
    let checked = copied.and_then(|()| {
        if hex(&hasher.finalize()) == expected {
            Ok(())
        } else {
            Err("the download does not match its checksum".to_owned())
        }
    });
    if let Err(e) = checked.and_then(|()| {
        make_executable(&part)?;
        fs::rename(&part, &file).map_err(|e| e.to_string())
    }) {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    Ok(file)
}

/// Lets an AppImage run; the other packages need nothing.
fn make_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let _ = path;
    Ok(())
}

/// Opens `file` for reading so that, on Windows, nothing can change or replace it while the
/// handle is open.
fn open_locked(file: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ alone: others may read and run it, not write, rename or delete it.
        options.share_mode(0x1);
    }
    options.open(file)
}

/// Starts installing the downloaded package; the program has to quit right after. The package
/// is checked once more right before, held so that it cannot change in between: it may have
/// lain in a folder of temporary files since it was downloaded.
///
/// - Windows: the installer, its signature checked ([`check_setup`]), runs silently (`/S`)
///   where Paxon NT is installed, after Windows asked for administrator rights; it waits for
///   this program to end and starts the new one (`/RELAUNCH`, see
///   `packaging/windows/paxon.nsi`). Declined rights are an error, and the program goes on.
/// - AppImage: the new file takes the old one's place (under its own name where the old one
///   had the name of its release, see `appimage_target`), and a shell starts it once this
///   program has quit.
/// - macOS: a shell script waits for the program to quit, puts the app from the disk image in
///   place of the bundle and starts it.
pub fn apply(install: &Install, download: &Download) -> Result<(), String> {
    let file = download.file.as_path();
    let mut held = open_locked(file).map_err(|e| e.to_string())?;
    if sha256_read(&mut held).map_err(|e| e.to_string())? != download.sha256 {
        return Err("the package changed after it was downloaded".into());
    }
    if *install == Install::WindowsSetup {
        let own = std::env::current_exe().map_err(|e| e.to_string())?;
        check_setup(file, &own)?;
    }
    let started = start(install, file);
    drop(held);
    started
}

fn start(install: &Install, file: &Path) -> Result<(), String> {
    match install {
        Install::WindowsSetup => run_elevated(file, "/S /RELAUNCH"),
        Install::AppImage(old) => {
            let target = appimage_target(file, old, &service_units());
            if target == *old {
                replace_file(file, old)?;
            } else {
                // A running AppImage keeps its file until it ends. Should the old one stay,
                // the new one still starts.
                let _ = fs::remove_file(old);
            }
            relaunch(&target, &[])
        }
        Install::MacApp(bundle) => {
            let script = file.with_file_name("apply.sh");
            fs::write(&script, MAC_SCRIPT).map_err(|e| e.to_string())?;
            std::process::Command::new("/bin/sh")
                .arg(&script)
                .arg(std::process::id().to_string())
                .arg(file)
                .arg(bundle)
                .spawn()
                .map(drop)
                .map_err(|e| e.to_string())
        }
    }
}

/// Starts `file` with `args` through the shell, which asks for administrator rights where
/// its manifest wants them (CreateProcess refuses such a program).
#[cfg(windows)]
fn run_elevated(file: &Path, args: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file, args) = (wide("open".as_ref()), wide(file.as_os_str()), wide(args.as_ref()));
    // SAFETY: all strings are NUL-terminated and live through the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // a value above 32 is success; 5 (SE_ERR_ACCESSDENIED) also when the rights were declined
    if result as isize > 32 {
        Ok(())
    } else {
        Err(format!("the installer did not start ({})", result as isize))
    }
}

#[cfg(not(windows))]
fn run_elevated(_file: &Path, _args: &str) -> Result<(), String> {
    Err("no Windows installer here".into())
}

/// Where the new AppImage `file` (downloaded beside the running one) goes: an `old` one under
/// the name of a release (`Paxon-4.0.4016-x86_64.AppImage`) gives way to the new one under its
/// own name, so that the name still tells the version; one renamed by the user is replaced
/// under that name. The menu entry follows the new file at its start (`paxon::desktop`); a
/// service of the core does not: an old file named by one of the `units` (their texts) keeps
/// its name (CC-27).
fn appimage_target(file: &Path, old: &Path, units: &[String]) -> PathBuf {
    if units.iter().any(|u| u.contains(old.to_string_lossy().as_ref())) {
        return old.to_path_buf();
    }
    let suffix = format!("-{}.AppImage", std::env::consts::ARCH);
    let released = old
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("Paxon-")?.strip_suffix(suffix.as_str()))
        .is_some_and(|version| parse_version(version).is_some());
    if released && file.parent() == old.parent() { file.to_path_buf() } else { old.to_path_buf() }
}

/// The texts of the systemd units of a core service that this program may have set up
/// (`paxon-core --install-service`; those of the packages never name an AppImage).
fn service_units() -> Vec<String> {
    let user = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let mut files = vec![PathBuf::from("/etc/systemd/system/paxon-core.service")];
    files.extend(user.map(|d| d.join("systemd/user/paxon-core.service")));
    files.iter().filter_map(|f| fs::read_to_string(f).ok()).collect()
}

/// Puts `file` in place of `target`. A running program keeps its old file on Linux.
fn replace_file(file: &Path, target: &Path) -> Result<(), String> {
    if file == target {
        return Ok(());
    }
    fs::rename(file, target).map_err(|e| e.to_string())
}

/// Has a shell start `program` with `args` once this process has ended.
pub fn relaunch(program: &Path, args: &[String]) -> Result<(), String> {
    relaunch_after(std::process::id(), program, args).map(drop)
}

fn relaunch_after(
    pid: u32,
    program: &Path,
    args: &[String],
) -> Result<std::process::Child, String> {
    std::process::Command::new("/bin/sh")
        .args(["-c", RELAUNCH_SCRIPT, "sh"])
        .arg(pid.to_string())
        .arg(program)
        .args(args)
        .spawn()
        .map_err(|e| e.to_string())
}

/// `sh -c RELAUNCH_SCRIPT sh <pid> <program> <argument>...`: starts the program with its
/// arguments once the process has ended.
const RELAUNCH_SCRIPT: &str =
    r#"pid=$1; shift; while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done; exec "$@""#;

/// `sh apply.sh <pid> <dmg> <bundle>`: once the process has ended (right away without a pid),
/// replaces the app bundle by the `Paxon.app` in the disk image and starts it. If anything
/// fails, the old bundle stays and starts again, and the script ends with 1. `PAXON_NO_OPEN`
/// leaves out the start (for the test, and for the core, whose service starts it).
const MAC_SCRIPT: &str = r#"#!/bin/sh
pid=$1 dmg=$2 app=$3 code=1
while [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
mnt=$(/usr/bin/mktemp -d) || exit 1
if /usr/bin/hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mnt" "$dmg" >/dev/null
then
  /bin/rm -rf "$app.new" "$app.old"
  if /usr/bin/ditto "$mnt/Paxon.app" "$app.new"; then
    if /bin/mv "$app" "$app.old"; then
      if /bin/mv "$app.new" "$app"; then
        code=0
        /bin/rm -rf "$app.old"
      else
        /bin/mv "$app.old" "$app"
      fi
    fi
  fi
  /bin/rm -rf "$app.new"
  /usr/bin/hdiutil detach "$mnt" >/dev/null
fi
/bin/rmdir "$mnt"
[ -n "$PAXON_NO_OPEN" ] || /usr/bin/open "$app"
exit $code
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_releases_count() {
        assert_eq!(newer("v4.0.4013", "4.0.4012").as_deref(), Some("4.0.4013"));
        assert_eq!(newer("4.1.4013", "4.0.4012").as_deref(), Some("4.1.4013"));
        assert_eq!(newer("v4.0.4012", "4.0.4012"), None);
        assert_eq!(newer("v4.0.4011", "4.0.4012"), None);
        assert_eq!(newer("v4.0.4013-beta", "4.0.4012"), None);
        assert_eq!(newer("v4.0.4013.1", "4.0.4012"), None);
        assert_eq!(newer("latest", "4.0.4012"), None);
        assert_eq!(newer("v4.0.4013", "rubbish"), None);
        // numbers, not text: 4.0.10000 is newer than 4.0.9999
        assert_eq!(newer("v4.0.10000", "4.0.9999").as_deref(), Some("4.0.10000"));
    }

    #[test]
    fn the_tag_comes_from_githubs_answer() {
        let json = r#"{"tag_name": "v4.0.4013", "name": "Paxon NT 4.0.4013", "draft": false}"#;
        assert_eq!(tag_of(json), Ok("v4.0.4013".into()));
        assert!(tag_of(r#"{"message": "Not Found"}"#).is_err());
        assert!(tag_of("<html>").is_err());
    }

    #[test]
    fn packages_are_named_as_the_release_workflow_names_them() {
        let setup = if cfg!(all(windows, target_arch = "x86")) {
            "Paxon-4.0.4013-windows7-x86-setup.exe"
        } else {
            "Paxon-4.0.4013-windows-x64-setup.exe"
        };
        assert_eq!(Install::WindowsSetup.asset("4.0.4013"), setup);
        let appimage = Install::AppImage("/home/u/Paxon.AppImage".into());
        assert_eq!(
            appimage.asset("4.0.4013"),
            format!("Paxon-4.0.4013-{}.AppImage", std::env::consts::ARCH)
        );
        let mac = Install::MacApp("/Applications/Paxon.app".into());
        assert_eq!(mac.asset("4.0.4013"), "Paxon-4.0.4013-macos-universal.dmg");
        assert_eq!(
            download_url("4.0.4013", "SHA256SUMS.txt"),
            "https://github.com/udvlp/Paxon-NT/releases/download/v4.0.4013/SHA256SUMS.txt"
        );
        assert_eq!(
            release_url("4.0.4013"),
            "https://github.com/udvlp/Paxon-NT/releases/tag/v4.0.4013"
        );
        assert_eq!(appimage.download_dir(), Some(PathBuf::from("/home/u")));
    }

    /// The packages the update downloads are among those the release notes list
    /// (`packaging/release-notes.md`, the downloads of every release).
    #[test]
    fn the_release_notes_list_the_packages_of_the_update() {
        let notes = include_str!("../../../packaging/release-notes.md");
        let mut names = vec![
            "Paxon-@RELEASE@-windows-x64-setup.exe".to_owned(),
            "Paxon-@RELEASE@-windows7-x86-setup.exe".to_owned(),
            Install::MacApp("/Applications/Paxon.app".into()).asset("@RELEASE@"),
        ];
        for arch in ["x86_64", "aarch64"] {
            names.push(format!("Paxon-@RELEASE@-{arch}.AppImage"));
        }
        names.push(Install::WindowsSetup.asset("@RELEASE@"));
        for name in names {
            assert!(notes.contains(&format!("(@DOWNLOAD@/{name})")), "{name}");
        }
    }

    #[test]
    fn checksums_come_from_sha256sums() {
        let sums = "ABC123  Paxon-4.0.4013-windows-x64.zip\n\
                    def456 *Paxon-4.0.4013-windows-x64-setup.exe\n";
        let setup = "Paxon-4.0.4013-windows-x64-setup.exe";
        assert_eq!(checksum_of(sums, setup).as_deref(), Some("def456"));
        assert_eq!(checksum_of(sums, "Paxon-4.0.4013-windows-x64.zip").as_deref(), Some("abc123"));
        assert_eq!(checksum_of(sums, "Paxon-4.0.4013-x86_64.AppImage"), None);
        assert_eq!(&hex(&Sha256::digest(b"abc"))[..8], "ba7816bf");
    }

    #[test]
    fn a_package_that_changed_after_its_download_is_not_started() {
        let dir = std::env::temp_dir().join(format!("paxon-apply-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("package");
        fs::write(&file, "checked").unwrap();
        let sha256 = sha256_of(&file).unwrap();
        fs::write(&file, "swapped").unwrap();
        let download = Download { file: file.clone(), sha256 };
        assert!(apply(&Install::WindowsSetup, &download).is_err());
        // Held for the check, the file cannot be replaced meanwhile on Windows.
        #[cfg(windows)]
        {
            let _held = open_locked(&file).unwrap();
            assert!(fs::write(&file, "again").is_err());
            assert!(fs::remove_file(&file).is_err());
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_bundle_is_found_from_the_program() {
        let exe = Path::new("/Applications/Paxon.app/Contents/MacOS/paxon");
        assert_eq!(bundle_of(exe), Some(PathBuf::from("/Applications/Paxon.app")));
        assert_eq!(bundle_of(Path::new("/usr/local/bin/paxon")), None);
        assert_eq!(bundle_of(Path::new("/x/Paxon.app/Contents/Resources/paxon")), None);
    }

    #[cfg(unix)]
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("paxon-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn a_new_appimage_takes_the_place_of_the_old() {
        let dir = scratch("appimage");
        let (new, old) = (dir.join("new.AppImage"), dir.join("Paxon.AppImage"));
        fs::write(&new, "new").unwrap();
        fs::write(&old, "old").unwrap();
        make_executable(&new).unwrap();
        replace_file(&new, &old).unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "new");
        assert!(!new.exists());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&old).unwrap().permissions().mode() & 0o777, 0o755);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_appimage_named_by_its_release_takes_the_new_name() {
        let arch = std::env::consts::ARCH;
        let new = PathBuf::from(format!("/home/u/Apps/Paxon-4.0.4017-{arch}.AppImage"));
        let released = PathBuf::from(format!("/home/u/Apps/Paxon-4.0.4015-{arch}.AppImage"));
        assert_eq!(appimage_target(&new, &released, &[]), new);
        // named by the unit of a core service: it keeps its name (CC-27)
        let unit = format!("[Service]\nExecStart={} --core --service\n", released.display());
        assert_eq!(appimage_target(&new, &released, &[unit]), released);
        let other = "[Service]\nExecStart=/usr/bin/paxon-core --service\n".to_string();
        assert_eq!(appimage_target(&new, &released, &[other]), new);
        // renamed by the user, elsewhere or of another kind: replaced under its name
        for old in [
            "/home/u/Apps/Paxon.AppImage".to_owned(),
            "/home/u/Apps/Paxon-latest.AppImage".to_owned(),
            format!("/home/u/Apps/Paxon-4.0-{arch}.AppImage"),
            "/home/u/Apps/Paxon-4.0.4015-other.AppImage".to_owned(),
            format!("/home/u/Other/Paxon-4.0.4015-{arch}.AppImage"),
        ] {
            assert_eq!(appimage_target(&new, Path::new(&old), &[]), PathBuf::from(&old), "{old}");
        }
    }

    /// Runs the script against a disk image made for the test, with an app bundle as stand-in.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_mac_script_puts_the_new_app_in_place() {
        use std::process::Command;
        let dir = scratch("mac-update");
        let source = dir.join("source/Paxon.app/Contents");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("version"), "new").unwrap();
        let app = dir.join("Applications/Paxon.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        fs::write(app.join("Contents/version"), "old").unwrap();
        let dmg = dir.join("Paxon.dmg");
        let made = Command::new("hdiutil")
            .args(["create", "-volname", "Paxon", "-format", "UDZO", "-srcfolder"])
            .arg(dir.join("source"))
            .arg(&dmg)
            .status()
            .unwrap();
        assert!(made.success());
        let script = dir.join("apply.sh");
        fs::write(&script, MAC_SCRIPT).unwrap();
        let mut gone = Command::new("true").spawn().unwrap();
        gone.wait().unwrap();
        let ran = Command::new("/bin/sh")
            .arg(&script)
            .arg(gone.id().to_string())
            .arg(&dmg)
            .arg(&app)
            .env("PAXON_NO_OPEN", "1")
            .status()
            .unwrap();
        assert!(ran.success());
        assert_eq!(fs::read_to_string(app.join("Contents/version")).unwrap(), "new");
        assert!(!dir.join("Applications/Paxon.app.new").exists());
        assert!(!dir.join("Applications/Paxon.app.old").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A disk image that cannot be used is an error, and the app stays as it was.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_not_replaced_is_told() {
        let dir = scratch("mac-no-update");
        let app = dir.join("Paxon.app");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("version"), "old").unwrap();
        let file = dir.join("Paxon.dmg");
        fs::write(&file, "no disk image").unwrap();
        let sha256 = sha256_of(&file).unwrap();
        let replaced = replace(&Install::MacApp(app.clone()), &Download { file, sha256 });
        assert!(replaced.is_err());
        assert_eq!(fs::read_to_string(app.join("version")).unwrap(), "old");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The program starts with its arguments as they are, once the process has ended.
    #[cfg(unix)]
    #[test]
    fn a_program_is_started_again_with_its_arguments() {
        let dir = std::env::temp_dir().join(format!("paxon-relaunch-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (program, told) = (dir.join("again"), dir.join("told"));
        let body = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", told.display());
        fs::write(&program, body).unwrap();
        make_executable(&program).unwrap();
        let mut running = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let args = ["--config", "/home/u/my settings.toml", "--lang", "$EN"].map(String::from);
        let mut shell = relaunch_after(running.id(), &program, &args).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!told.exists(), "started too early");
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(shell.wait().unwrap().success());
        assert_eq!(fs::read_to_string(&told).unwrap(), args.join("\n") + "\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Asks GitHub for real: `cargo test -p update reaches_github -- --ignored`.
    #[test]
    #[ignore]
    fn reaches_github() {
        let tag = fetch_latest().unwrap();
        assert!(parse_version(&tag).is_some(), "{tag}");
    }

    /// Downloads and checks this system's package of the latest release for real:
    /// `cargo test -p update downloads_the_package -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_the_package() {
        let version = fetch_latest().unwrap().trim_start_matches('v').to_owned();
        let install = if cfg!(windows) {
            Install::WindowsSetup
        } else if cfg!(target_os = "macos") {
            Install::MacApp("/Applications/Paxon.app".into())
        } else {
            Install::AppImage(std::env::temp_dir().join("Paxon.AppImage"))
        };
        let mut last = (0, None);
        let first = download(&install, &version, |done, total| last = (done, total)).unwrap();
        let size = fs::metadata(&first.file).unwrap().len();
        assert_eq!(last, (size, Some(size)));
        let mut called = false;
        assert_eq!(download(&install, &version, |_, _| called = true).unwrap(), first);
        assert!(!called);
        fs::remove_file(&first.file).unwrap();
    }
}
