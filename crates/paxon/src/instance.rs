//! One program per settings file: the first start holds a lock on
//! `paxon.lock` next to the settings; a second start finds it held, brings the running
//! program's window to the front and ends. On Windows it finds the window by its caption
//! (FindWindow, SetForegroundWindow); elsewhere the first start listens on a port of the
//! local machine named in `paxon.port`, and the second asks there for the window.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The name in the caption of the main window.
pub const WINDOW_CAPTION: &str = "Paxon NT";

/// The caption of the main window with major, minor version and build: "Paxon NT 4.0.4005".
pub fn window_caption() -> String {
    format!("{WINDOW_CAPTION} {}", crate::version::release())
}

/// The lock of this start, held as long as the returned file is open. None when another
/// program holds it. Without a settings folder, or when the lock file cannot be made, the
/// program starts anyway.
pub fn claim(settings: Option<&Path>) -> Option<Option<File>> {
    let Some(lock) = settings.map(|p| p.with_file_name("paxon.lock")) else {
        return Some(None);
    };
    if let Some(dir) = lock.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(file) = OpenOptions::new().create(true).truncate(false).write(true).open(&lock) else {
        return Some(None);
    };
    match file.try_lock() {
        Ok(()) => Some(Some(file)),
        Err(TryLockError::WouldBlock) => None,
        Err(TryLockError::Error(_)) => Some(None),
    }
}

/// What a second start sends to the first.
const ACTIVATE: &[u8] = b"activate\n";

/// The file with the port of the first start, next to the settings.
fn port_file(settings: &Path) -> PathBuf {
    settings.with_file_name("paxon.port")
}

/// The first start (other systems than Windows): listens on a port of the local machine,
/// written to `paxon.port`; each request of a second start sets `asked` and calls `wake`.
/// False when there is no port.
#[cfg_attr(windows, allow(dead_code))]
pub fn listen(settings: &Path, asked: Arc<AtomicBool>, wake: impl Fn() + Send + 'static) -> bool {
    let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return false };
    let Ok(addr) = listener.local_addr() else { return false };
    if std::fs::write(port_file(settings), addr.port().to_string()).is_err() {
        return false;
    }
    std::thread::Builder::new()
        .name("instance".into())
        .spawn(move || {
            let streams = listener.incoming().map(|s| {
                s.inspect(|s| {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                })
            });
            serve(streams, ACCEPT_PAUSE, || {
                asked.store(true, Ordering::SeqCst);
                wake();
            });
        })
        .is_ok()
}

/// The pause after a failed `accept`: an error that stays (no file descriptors left) must
/// not keep a processor busy.
#[cfg_attr(windows, allow(dead_code))]
const ACCEPT_PAUSE: Duration = Duration::from_secs(1);

/// Reads the requests of `streams` and calls `activate` for each that asks for the window;
/// a stream that could not be accepted is followed by `pause`.
fn serve<S: Read>(
    streams: impl Iterator<Item = std::io::Result<S>>,
    pause: Duration,
    mut activate: impl FnMut(),
) {
    for stream in streams {
        let Ok(mut stream) = stream else {
            std::thread::sleep(pause);
            continue;
        };
        let mut got = Vec::new();
        let _ = (&mut stream).take(ACTIVATE.len() as u64).read_to_end(&mut got);
        if got == ACTIVATE {
            activate();
        }
    }
}

/// The end of the first start (other systems than Windows): `paxon.port` goes, so that a
/// later start does not ask a port nobody listens on (or another program has got).
#[cfg_attr(windows, allow(dead_code))]
pub fn stop_listening(settings: &Path) {
    let _ = std::fs::remove_file(port_file(settings));
}

/// A second start (other systems than Windows): asks the running program for its window.
/// False when no program answers.
#[cfg_attr(windows, allow(dead_code))]
pub fn ask_running(settings: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(port_file(settings)) else { return false };
    let Ok(port) = text.trim().parse::<u16>() else { return false };
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return false;
    };
    stream.write_all(ACTIVATE).is_ok()
}

/// Brings the window of the running program to the front.
#[cfg(windows)]
pub fn activate_running(_settings: Option<&Path>) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn SetForegroundWindow(h: isize) -> i32;
        fn ShowWindow(h: isize, cmd: i32) -> i32;
        fn IsIconic(h: isize) -> i32;
    }
    const SW_RESTORE: i32 = 9;
    let title: Vec<u16> = window_caption().encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated title; the handle is only passed back to user32
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if h != 0 {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
}

/// Other systems: the running program is asked for its window (`listen`); the window manager
/// decides whether it comes to the front (Wayland may only mark it).
#[cfg(not(windows))]
pub fn activate_running(settings: Option<&Path>) {
    if let Some(s) = settings {
        ask_running(s);
    }
}

/// The program is a Windows GUI program (no console window of its own). Started from a console
/// without redirected output, it writes there all the same (`--version`, `--check`, messages on
/// stderr): it attaches to the parent's console.
#[cfg(windows)]
pub fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    // SAFETY: plain kernel32 calls without pointers
    unsafe {
        let unset = |h: isize| h == 0 || h == -1;
        if unset(GetStdHandle(STD_OUTPUT_HANDLE)) || unset(GetStdHandle(STD_ERROR_HANDLE)) {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
pub fn attach_console() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_with_the_version() {
        assert_eq!(window_caption(), "Paxon NT 4.0.4005");
    }

    #[test]
    fn a_second_claim_finds_the_lock_held() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let first = claim(Some(&settings)).expect("first start");
        assert!(first.is_some());
        assert!(claim(Some(&settings)).is_none(), "second start");
        drop(first);
        assert!(claim(Some(&settings)).is_some(), "after the first has ended");
        assert!(matches!(claim(None), Some(None)));
    }

    #[test]
    fn a_second_start_asks_the_first_for_its_window() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert!(!ask_running(&settings), "nobody listens yet");
        let asked = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(listen(&settings, asked.clone(), move || {
            let _ = tx.send(());
        }));
        assert!(ask_running(&settings));
        rx.recv_timeout(Duration::from_secs(5)).expect("woken");
        assert!(asked.swap(false, Ordering::SeqCst));
        // anything else is no request
        let port: u16 = std::fs::read_to_string(port_file(&settings)).unwrap().parse().unwrap();
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.write_all(b"hallo\n").unwrap();
        drop(s);
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        assert!(!asked.load(Ordering::SeqCst));
        // at the end the port file goes: nobody is asked on a port that is not ours any more
        stop_listening(&settings);
        assert!(!port_file(&settings).exists());
        assert!(!ask_running(&settings));
    }

    /// A failing `accept` is waited out, it does not spin; the requests after it still count.
    #[test]
    fn failed_accepts_pause_the_listener() {
        let failed = || Err(std::io::Error::other("too many open files"));
        let streams: Vec<std::io::Result<&[u8]>> =
            vec![failed(), failed(), failed(), Ok(ACTIVATE), Ok(b"hallo\n"), Ok(ACTIVATE)];
        let pause = Duration::from_millis(30);
        let started = std::time::Instant::now();
        let mut activated = 0;
        serve(streams.into_iter(), pause, || activated += 1);
        assert_eq!(activated, 2);
        assert!(started.elapsed() >= pause * 3, "{:?}", started.elapsed());
    }
}
