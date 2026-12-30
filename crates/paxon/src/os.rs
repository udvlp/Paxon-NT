//! What the program asks of the operating system: open a web page or a folder in the
//! programs the user has chosen for them, and the file dialogs.

#[cfg(not(target_family = "wasm"))]
use std::io;
#[cfg(not(target_family = "wasm"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_family = "wasm"))]
use std::process::{Command, Stdio};

#[cfg(target_family = "wasm")]
mod browser;
#[cfg(target_family = "wasm")]
pub use browser::*;

/// Starts `program` with `args` without waiting for it and without a console of its own.
#[cfg(not(target_family = "wasm"))]
fn spawn(program: &str, args: &[&std::ffi::OsStr]) -> io::Result<()> {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        c.creation_flags(0x0800_0000);
    }
    let child = c.spawn()?;
    // a program that has ended stays in the process list until somebody asks for its result
    #[cfg(unix)]
    let _ = std::thread::Builder::new().name("program opened".into()).spawn(move || {
        let mut child = child;
        child.wait()
    });
    #[cfg(windows)]
    drop(child);
    Ok(())
}

/// Opens `target` (a URL or a path) with the program the system has for it.
#[cfg(not(target_family = "wasm"))]
fn open(target: &std::ffi::OsStr) -> io::Result<()> {
    if cfg!(windows) {
        // FileProtocolHandler takes URLs and paths and does not go through a shell
        spawn("rundll32", &["url.dll,FileProtocolHandler".as_ref(), target])
    } else if cfg!(target_os = "macos") {
        spawn("open", &[target])
    } else {
        spawn("xdg-open", &[target])
    }
}

/// Opens a web page in the browser.
#[cfg(not(target_family = "wasm"))]
pub fn open_url(url: &str) -> io::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a web address"));
    }
    open(url.as_ref())
}

/// Opens the file `path` in the program the system has for it (a log in the text editor).
#[cfg(not(target_family = "wasm"))]
pub fn open_file(path: &Path) -> io::Result<()> {
    if !path.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, path.display().to_string()));
    }
    open(path.as_os_str())
}

/// The system's simple beep: `MessageBeep(0xFFFFFFFF)` on Windows, `NSBeep` on macOS, the
/// X11 bell elsewhere (the desktop plays its alert sound for it; under Wayland through
/// XWayland). Without an X display a BEL on the terminal.
#[cfg(not(target_family = "wasm"))]
pub fn beep() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBeep(kind: u32) -> i32;
        }
        // SAFETY: MessageBeep takes a plain number and has no other preconditions.
        unsafe {
            MessageBeep(0xFFFF_FFFF);
        }
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "AppKit", kind = "framework")]
        unsafe extern "C" {
            fn NSBeep();
        }
        // SAFETY: NSBeep takes no arguments and has no preconditions.
        unsafe {
            NSBeep();
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if !x11_bell() {
        use std::io::Write;
        let _ = io::stderr().write_all(b"\x07");
    }
}

/// Rings the bell of the X display (`$DISPLAY`) at the volume the user has set; false without
/// libX11 or a display.
#[cfg(all(unix, not(target_os = "macos")))]
fn x11_bell() -> bool {
    let Ok(xlib) = x11_dl::xlib::Xlib::open() else { return false };
    // SAFETY: the display is checked for null and closed again (which sends the request);
    // XBell takes it and a percentage.
    unsafe {
        let display = (xlib.XOpenDisplay)(std::ptr::null());
        if display.is_null() {
            return false;
        }
        (xlib.XBell)(display, 0);
        (xlib.XCloseDisplay)(display);
    }
    true
}

/// The pairs of a filter text (`Name|*.ext|Name|*.*`) as (name, extensions); `*.*` and
/// `*` mean every file.
pub fn delphi_filter(filter: &str) -> Vec<(String, Vec<String>)> {
    let parts: Vec<&str> = filter.split('|').collect();
    parts
        .chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| {
            let exts = p[1]
                .split(';')
                .map(|m| {
                    let m = m.trim();
                    if m == "*.*" || m == "*" {
                        "*".to_string()
                    } else {
                        m.trim_start_matches("*.").to_string()
                    }
                })
                .collect();
            (p[0].to_string(), exts)
        })
        .collect()
}

/// The filters as rfd's dialogs on macOS take them, to open a file or to `save` one: "*" is an
/// extension like any other there, which no file has, so that the panel greys all of them out.
/// To open, one list of extensions stands for all filters: none if one of them means every
/// file. To save, the user chooses between them, and one without extensions takes every name.
#[cfg(not(target_family = "wasm"))]
fn macos_filters(
    mut filters: Vec<(String, Vec<String>)>,
    save: bool,
) -> Vec<(String, Vec<String>)> {
    let every = |(_, exts): &(String, Vec<String>)| exts.iter().any(|e| e == "*");
    if !save && filters.iter().any(every) {
        return Vec::new();
    }
    for f in filters.iter_mut().filter(|f| every(f)) {
        f.1.clear();
    }
    filters
}

#[cfg(not(target_family = "wasm"))]
fn with_filter(mut d: rfd::FileDialog, filter: &str, save: bool) -> rfd::FileDialog {
    let mut filters = delphi_filter(filter);
    if cfg!(target_os = "macos") {
        filters = macos_filters(filters, save);
    }
    for (name, exts) in filters {
        d = d.add_filter(name, &exts);
    }
    d
}

/// The system's dialog to choose files to open (several at once), with the filter of the send
/// wizard.
#[cfg(not(target_family = "wasm"))]
pub fn pick_files(title: &str, dir: &Path) -> Vec<PathBuf> {
    let mut d = with_filter(
        rfd::FileDialog::new().set_title(title),
        i18n::send_file::OPEN_DIALOG_FILTER.text(),
        false,
    );
    if dir.is_dir() {
        d = d.set_directory(dir);
    }
    d.pick_files().unwrap_or_default()
}

/// The system's dialog to choose one file to open; `filter` as for [`delphi_filter`].
#[cfg(not(target_family = "wasm"))]
pub fn pick_file(title: &str, dir: &Path, filter: &str) -> Option<PathBuf> {
    let mut d = with_filter(rfd::FileDialog::new().set_title(title), filter, false);
    if dir.is_dir() {
        d = d.set_directory(dir);
    }
    d.pick_file()
}

/// The system's dialog to choose a folder, starting at `dir`.
#[cfg(not(target_family = "wasm"))]
pub fn pick_folder(title: &str, dir: &Path) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(title);
    if dir.is_dir() {
        d = d.set_directory(dir);
    }
    d.pick_folder()
}

/// The system's dialog to choose a file to save to; `name` is suggested; `filter` as for
/// [`delphi_filter`].
#[cfg(not(target_family = "wasm"))]
pub fn pick_save(title: &str, dir: &Path, name: &str, filter: &str) -> Option<PathBuf> {
    let mut d =
        with_filter(rfd::FileDialog::new().set_title(title).set_file_name(name), filter, true);
    if dir.is_dir() {
        d = d.set_directory(dir);
    }
    d.save_file()
}

/// The program's App Paths entry under HKEY_CURRENT_USER (since Windows 7; no administrator
/// rights needed), so that "Ausführen" finds it by name. Written only when it names another
/// file; elsewhere than on Windows nothing to do. True when it was written.
#[cfg(not(target_family = "wasm"))]
pub fn register_app_path(exe: &Path) -> io::Result<bool> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        /// Where Windows looks for programs started by name.
        const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
        let Some(name) = exe.file_name() else { return Ok(false) };
        let (k, _) =
            RegKey::predef(HKEY_CURRENT_USER).create_subkey(Path::new(APP_PATHS).join(name))?;
        let current: Option<String> = k.get_value("").ok();
        let exe = exe.to_string_lossy();
        if !app_path_differs(current.as_deref(), &exe) {
            return Ok(false);
        }
        k.set_value("", &exe.as_ref())?;
        Ok(true)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Ok(false)
    }
}

/// Whether the App Paths entry `current` must be written for the program file `exe` (case
/// does not matter).
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
#[cfg(not(target_family = "wasm"))]
fn app_path_differs(current: Option<&str>, exe: &str) -> bool {
    current.is_none_or(|c| c.to_lowercase() != exe.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_path_written_only_for_another_file() {
        let exe = r"C:\Program Files\Paxon NT\paxon.exe";
        assert!(app_path_differs(None, exe));
        assert!(app_path_differs(Some(""), exe));
        assert!(app_path_differs(Some(r"D:\Alt\paxon.exe"), exe));
        assert!(!app_path_differs(Some(exe), exe));
        assert!(!app_path_differs(Some(r"c:\program files\paxon nt\PAXON.EXE"), exe));
    }

    #[test]
    fn only_web_addresses_are_opened_as_urls() {
        assert!(open_url("file:///etc/passwd").is_err());
        assert!(open_url("calc.exe").is_err());
    }

    /// A program that has been started and has ended is gone from the process list.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_that_has_ended_is_no_zombie() {
        use portable::time::{Duration, Instant};
        spawn("true", &[]).expect("true");
        // pid (name) state parent ...
        let me = std::process::id().to_string();
        let running = || {
            portable::fs::read_dir("/proc").expect("/proc").flatten().any(|d| {
                let stat = portable::fs::read_to_string(d.path().join("stat")).unwrap_or_default();
                stat.contains("(true)") && stat.split(' ').nth(3) == Some(&me)
            })
        };
        let end = Instant::now() + Duration::from_secs(10);
        while running() {
            assert!(Instant::now() < end, "still in the process list");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn delphi_filters() {
        let f = delphi_filter("Text Dateien (*.txt)|*.txt|Alle Dateien (*.*)|*.*");
        assert_eq!(
            f,
            vec![
                ("Text Dateien (*.txt)".to_string(), vec!["txt".to_string()]),
                ("Alle Dateien (*.*)".to_string(), vec!["*".to_string()])
            ]
        );
        assert_eq!(delphi_filter("Klang-Dateien (*.wav)|*.wav;*.WAV")[0].1, ["wav", "WAV"]);
    }

    /// No "*" reaches the panels of macOS: they would grey out every file.
    #[test]
    fn filters_on_macos() {
        let filters = |filter, save| macos_filters(delphi_filter(filter), save);
        let (all, text) = ("Alle Dateien (*)|*.*", "Text|*.txt|Alle Dateien (*.*)|*.*");
        assert!(filters(all, false).is_empty() && filters(text, false).is_empty());
        assert_eq!(filters("Bilder|*.png;*.jpg", false)[0].1, ["png", "jpg"]);
        let save = filters(text, true);
        assert_eq!(save[0].1, ["txt"]);
        assert_eq!(save[1], ("Alle Dateien (*.*)".to_string(), Vec::new()));
    }
}
