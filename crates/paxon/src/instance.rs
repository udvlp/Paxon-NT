//! One program per settings file: the first start holds a lock on `paxon.lock` next to the
//! settings and writes its process ID into it, on Windows also the handle of its main window.
//! A second start finds the lock held, brings the running program's window to the front and
//! ends. On Windows it takes the window from `paxon.lock` (checked against the process ID);
//! elsewhere the first start listens on a port of the local machine named in `paxon.port`,
//! and the second asks there for the window. When no window can be brought to the front, the
//! second start says that Paxon is running already.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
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

/// The lock file next to the settings.
fn lock_file(settings: &Path) -> PathBuf {
    settings.with_file_name("paxon.lock")
}

/// The program that holds the lock, as it wrote itself into `paxon.lock`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owner {
    /// Its process ID; 0: not written (yet).
    pub pid: u32,
    /// The handle of its main window (Windows); 0: none yet.
    pub window: isize,
}

impl Owner {
    /// The text of `paxon.lock`: `pid <n>` and, once there is one, `window <n>`, a line each.
    fn to_text(self) -> String {
        let mut text = format!("pid {}\n", self.pid);
        if self.window != 0 {
            text.push_str(&format!("window {}\n", self.window));
        }
        text
    }

    /// What `paxon.lock` says; lines it does not know are passed over.
    fn parse(text: &str) -> Owner {
        let mut owner = Owner::default();
        for line in text.lines() {
            match line.trim().split_once(' ') {
                Some(("pid", n)) => owner.pid = n.trim().parse().unwrap_or(0),
                Some(("window", n)) => owner.window = n.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
        owner
    }
}

/// The lock of this start, held as long as it lives.
#[derive(Debug)]
pub struct Lock {
    file: File,
}

impl Lock {
    /// Writes `owner` into the lock file, in place of what was there.
    fn write(&self, owner: Owner) -> std::io::Result<()> {
        let mut f = &self.file;
        f.set_len(0)?;
        f.rewind()?;
        f.write_all(owner.to_text().as_bytes())
    }

    /// Windows: writes the handle of the main window (the top-level window of this process
    /// whose caption begins with [`WINDOW_CAPTION`]) next to the process ID, for a second
    /// start to bring it to the front. True when it was found. Other systems: nothing to do.
    pub fn record_window(&self) -> bool {
        #[cfg(windows)]
        if let Some(window) = win::own_main_window() {
            return self.write(Owner { pid: std::process::id(), window }).is_ok();
        }
        false
    }
}

/// How long a lock whose owner has ended is tried again before the start goes on without it.
const STALE_WAIT: Duration = Duration::from_secs(1);

/// The lock of this start. None when a running program holds it. Without a settings folder,
/// or when the lock file cannot be made, the program starts anyway (`Some(None)`). A lock
/// file left by a program that has ended is taken over; so is one still held although the
/// process it names has gone (whoever holds it is no Paxon).
pub fn claim(settings: Option<&Path>) -> Option<Option<Lock>> {
    let Some(path) = settings.map(lock_file) else {
        return Some(None);
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(file) = OpenOptions::new().create(true).truncate(false).write(true).open(&path) else {
        return Some(None);
    };
    let started = std::time::Instant::now();
    loop {
        match try_lock(&file) {
            Ok(true) => {
                let lock = Lock { file };
                let _ = lock.write(Owner { pid: std::process::id(), window: 0 });
                return Some(Some(lock));
            }
            Ok(false) => {}
            Err(_) => return Some(None),
        }
        let owner = read_owner(&path);
        // a running program, or one that is starting and has not written itself yet
        if owner.pid == 0 || is_running(owner.pid) {
            return None;
        }
        if started.elapsed() >= STALE_WAIT {
            return Some(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// What the lock file next to `settings` says about the program holding it.
fn read_owner(lock: &Path) -> Owner {
    std::fs::read_to_string(lock).map(|t| Owner::parse(&t)).unwrap_or_default()
}

/// Locks `file` for this process: true, or false if another holds it. On Windows the lock
/// is on one byte far behind the text, which stays readable for a second start (a lock of
/// the whole file, as `File::try_lock` takes it there, would keep it from reading); it
/// still overlaps the lock of the whole file that earlier versions took.
#[cfg(windows)]
fn try_lock(file: &File) -> std::io::Result<bool> {
    win::lock_far_byte(file)
}

#[cfg(not(windows))]
fn try_lock(file: &File) -> std::io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Whether the process `pid` is running.
#[cfg(windows)]
fn is_running(pid: u32) -> bool {
    win::is_running(pid)
}

#[cfg(unix)]
fn is_running(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return false };
    // SAFETY: signal 0 only checks that the process exists and may be signalled
    let r = unsafe { libc::kill(pid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(any(windows, unix)))]
fn is_running(_pid: u32) -> bool {
    true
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

/// Brings the window of the running program to the front: the one named in `paxon.lock` if
/// it is a window of the process named there, else (the program is still starting) a visible
/// top-level window of that process. False when there is none.
#[cfg(windows)]
pub fn activate_running(settings: Option<&Path>) -> bool {
    let Some(s) = settings else { return false };
    let owner = read_owner(&lock_file(s));
    owner.pid != 0 && win::activate(owner)
}

/// Other systems: the running program is asked for its window (`listen`); the window manager
/// decides whether it comes to the front (Wayland may only mark it). False when no program
/// answers.
#[cfg(not(windows))]
pub fn activate_running(settings: Option<&Path>) -> bool {
    settings.is_some_and(ask_running)
}

/// Tells that Paxon runs already with these settings, when its window could not be brought
/// to the front.
pub fn tell_running() {
    let _ = rfd::MessageDialog::new()
        .set_title(WINDOW_CAPTION)
        .set_description(i18n::tr!(i18n::main::ALREADY_RUNNING))
        .set_level(rfd::MessageLevel::Info)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

/// The calls into kernel32 and user32 for the lock and the window.
#[cfg(windows)]
mod win {
    use super::{Owner, WINDOW_CAPTION};
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: isize,
    }

    type EnumProc = unsafe extern "system" fn(h: isize, data: isize) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LockFileEx(
            file: isize,
            flags: u32,
            reserved: u32,
            low: u32,
            high: u32,
            overlapped: *mut Overlapped,
        ) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetExitCodeProcess(process: isize, code: *mut u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(proc: EnumProc, data: isize) -> i32;
        fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
        fn GetWindowTextW(h: isize, text: *mut u16, max: i32) -> i32;
        fn GetWindow(h: isize, cmd: u32) -> isize;
        fn IsWindow(h: isize) -> i32;
        fn IsWindowVisible(h: isize) -> i32;
        fn IsIconic(h: isize) -> i32;
        fn ShowWindow(h: isize, cmd: i32) -> i32;
        fn SetForegroundWindow(h: isize) -> i32;
    }

    const LOCKFILE_FAIL_IMMEDIATELY: u32 = 1;
    const LOCKFILE_EXCLUSIVE_LOCK: u32 = 2;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const ERROR_ACCESS_DENIED: i32 = 5;
    const STILL_ACTIVE: u32 = 259;
    const GW_OWNER: u32 = 4;
    const SW_RESTORE: i32 = 9;

    /// Locks the byte at 2^63 of `file`: true, or false if another process holds it.
    pub fn lock_far_byte(file: &File) -> std::io::Result<bool> {
        let mut o = Overlapped {
            internal: 0,
            internal_high: 0,
            offset: 0,
            offset_high: 0x8000_0000,
            event: 0,
        };
        let flags = LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY;
        // SAFETY: the handle of an open file; `o` lives through the call, which does not
        // return before it is done (FAIL_IMMEDIATELY, a handle without FILE_FLAG_OVERLAPPED)
        let ok = unsafe { LockFileEx(file.as_raw_handle() as isize, flags, 0, 1, 0, &mut o) };
        if ok != 0 {
            return Ok(true);
        }
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(ERROR_LOCK_VIOLATION) { Ok(false) } else { Err(e) }
    }

    pub fn is_running(pid: u32) -> bool {
        // SAFETY: plain kernel32 calls; the handle is closed again
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h == 0 {
                // a process of another user that may not be asked runs all the same
                return std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ACCESS_DENIED);
            }
            let mut code = 0;
            let ok = GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
            ok == 0 || code == STILL_ACTIVE
        }
    }

    fn process_of(h: isize) -> u32 {
        let mut pid = 0;
        // SAFETY: `pid` is written by the call; an invalid handle gives 0
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        pid
    }

    fn caption(h: isize) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: the length passed is that of `buf`
        let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..usize::try_from(n).unwrap_or(0).min(buf.len())])
    }

    /// The top-level windows without owner of the process `pid`, as `(handle, caption,
    /// visible)`.
    fn windows_of(pid: u32) -> Vec<(isize, String, bool)> {
        struct Search {
            pid: u32,
            found: Vec<(isize, String, bool)>,
        }
        unsafe extern "system" fn each(h: isize, data: isize) -> i32 {
            // SAFETY: `data` is the `Search` of `windows_of`, alive during EnumWindows
            let search = unsafe { &mut *(data as *mut Search) };
            // SAFETY: `h` is a window EnumWindows hands over
            if process_of(h) == search.pid && unsafe { GetWindow(h, GW_OWNER) } == 0 {
                let visible = unsafe { IsWindowVisible(h) } != 0;
                search.found.push((h, caption(h), visible));
            }
            1
        }
        let mut search = Search { pid, found: Vec::new() };
        // SAFETY: the callback gets the pointer to `search`, which outlives the call
        unsafe { EnumWindows(each, &mut search as *mut Search as isize) };
        search.found
    }

    /// The main window of this process: the window without owner whose caption begins with
    /// [`WINDOW_CAPTION`].
    pub fn own_main_window() -> Option<isize> {
        windows_of(std::process::id())
            .into_iter()
            .find(|(_, caption, _)| caption.starts_with(WINDOW_CAPTION))
            .map(|(h, _, _)| h)
    }

    /// Brings the window of `owner` to the front; see [`super::activate_running`].
    pub fn activate(owner: Owner) -> bool {
        // SAFETY: IsWindow takes any value
        let named = owner.window != 0
            && unsafe { IsWindow(owner.window) } != 0
            && process_of(owner.window) == owner.pid;
        let h = if named {
            owner.window
        } else {
            let windows = windows_of(owner.pid);
            let visible = windows.iter().filter(|(_, _, v)| *v);
            let Some(&(h, _, _)) = visible
                .clone()
                .find(|(_, c, _)| c.starts_with(WINDOW_CAPTION))
                .or_else(|| visible.clone().next())
            else {
                return false;
            };
            h
        };
        // SAFETY: a window of the running program; user32 checks the handle
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
        true
    }
}

/// The program is a Windows GUI program (no console window of its own). Started from a console
/// without redirected output, it writes there all the same (`--version`, the usage, messages on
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

    /// The holder writes itself into the lock file, which a second start can read while the
    /// lock is held (on Windows the lock does not cover the text).
    #[test]
    fn the_lock_names_its_holder() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        // left by a program that has ended: taken over
        std::fs::write(lock_file(&settings), "pid 4294967295\nwindow 1234\n").unwrap();
        let lock = claim(Some(&settings)).expect("not held").expect("a lock");
        let me = Owner { pid: std::process::id(), window: 0 };
        assert_eq!(read_owner(&lock_file(&settings)), me);
        lock.write(Owner { window: 42, ..me }).unwrap();
        assert_eq!(read_owner(&lock_file(&settings)), Owner { window: 42, ..me });
        // a running holder (this process) keeps it
        assert!(claim(Some(&settings)).is_none());
        // the test runs without a main window
        assert!(!lock.record_window());
    }

    #[test]
    fn the_text_of_the_lock() {
        let owner = Owner { pid: 1234, window: 0x1_0042 };
        assert_eq!(owner.to_text(), "pid 1234\nwindow 65602\n");
        assert_eq!(Owner::parse(&owner.to_text()), owner);
        assert_eq!(Owner::parse("pid 7\r\n"), Owner { pid: 7, window: 0 });
        // an empty file (the holder has not written yet), the file of an earlier version
        assert_eq!(Owner::parse(""), Owner::default());
        assert_eq!(Owner::parse("pid x\nsomething else\n"), Owner::default());
    }

    #[test]
    fn running_processes() {
        assert!(is_running(std::process::id()));
        assert!(!is_running(u32::MAX - 1));
    }

    /// The window named in the lock file counts only as a window of the process named there.
    #[cfg(windows)]
    #[test]
    fn no_window_of_another_process_is_activated() {
        assert!(!win::activate(Owner { pid: u32::MAX - 1, window: 0 }));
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
