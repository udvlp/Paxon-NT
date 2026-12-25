//! The end of the session (logoff, shutdown: WM_ENDSESSION; console programs: Ctrl+C and the
//! console's events) and termination signals (SIGTERM, SIGHUP, SIGINT): the program ends as if
//! its main window were closed (`paxon-core`: as if a client ended it), with everything the
//! normal end writes (window place and panel heights, settings, station database, console
//! buffers, the links kept for the next start), before the process goes.
//!
//! A watcher asks the event loop to end (`take_asked`, after a wake). On Windows a hidden
//! window of its own thread gets WM_ENDSESSION and holds it until the program reports that
//! it has ended (`done`), since the session may end as soon as the message returns; a console
//! handler does the same for Ctrl+C, Ctrl+Break and the closing of the console. On other
//! systems a signal handler passes the signal through a pipe to a thread; a second signal
//! ends the process at once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

/// The class of the hidden window that gets WM_ENDSESSION; the setup finds the programs by it
/// (`running`), also those of older versions: it stays.
#[cfg(windows)]
pub const CLASS: &str = "PaxonNTSession";

/// The longest a session end waits for the program.
#[cfg_attr(not(windows), allow(dead_code))]
const WAIT_AT_MOST: Duration = Duration::from_secs(30);

type Wake = Box<dyn Fn() -> bool + Send + Sync>;

struct State {
    asked: AtomicBool,
    ended: Mutex<bool>,
    cv: Condvar,
    wake: Wake,
}

static STATE: OnceLock<State> = OnceLock::new();
/// An end asked for before the watcher started ([`end`]).
static PENDING: AtomicBool = AtomicBool::new(false);

/// Starts watching for the end of the session; `wake` wakes the event loop.
pub fn watch(wake: impl Fn() -> bool + Send + Sync + 'static) {
    let state = State {
        asked: AtomicBool::new(false),
        ended: Mutex::new(false),
        cv: Condvar::new(),
        wake: Box::new(wake),
    };
    if STATE.set(state).is_ok() {
        sys::start();
        if PENDING.swap(false, Ordering::SeqCst) {
            request();
        }
    }
}

/// Ends the program as the end of the session would (the service manager stops the
/// service); asked before [`watch`], when the watcher starts.
pub fn end() {
    PENDING.store(true, Ordering::SeqCst);
    if STATE.get().is_some() && PENDING.swap(false, Ordering::SeqCst) {
        request();
    }
}

/// Whether the program was asked to end, without a watcher too (a helper that only waits).
pub fn ending() -> bool {
    PENDING.load(Ordering::SeqCst) || STATE.get().is_some_and(|s| s.asked.load(Ordering::SeqCst))
}

/// Whether the program is to end now (once).
pub fn take_asked() -> bool {
    STATE.get().is_some_and(|s| s.asked.swap(false, Ordering::SeqCst))
}

/// The program has ended and written what it keeps: the session may end.
pub fn done() {
    if let Some(s) = STATE.get() {
        *s.ended.lock().unwrap_or_else(|e| e.into_inner()) = true;
        s.cv.notify_all();
    }
}

/// Asks the event loop to end the program.
fn request() {
    if let Some(s) = STATE.get() {
        s.asked.store(true, Ordering::SeqCst);
        (s.wake)();
    }
}

/// Waits until the program has ended (`done`), at most `limit`.
#[cfg_attr(not(windows), allow(dead_code))]
fn wait_ended(limit: Duration) {
    let Some(s) = STATE.get() else { return };
    let ended = s.ended.lock().unwrap_or_else(|e| e.into_inner());
    let _ = s.cv.wait_timeout_while(ended, limit, |e| !*e);
}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_ENDSESSION: u32 = 0x0016;

    type WndProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: WndProc,
        cls_extra: i32,
        wnd_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        #[allow(clippy::too_many_arguments)]
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *mut c_void,
        ) -> isize;
        fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    const CTRL_LOGOFF_EVENT: u32 = 5;
    const ENDSESSION_LOGOFF: isize = 0x8000_0000_u32 as i32 as isize;

    /// Whether a logoff is some user's, not the end of this program: a service of the service
    /// control manager outlives every user's session (it gets the logoff of all of them).
    fn others_logoff() -> bool {
        crate::service::windows::in_service()
    }

    /// Ctrl+C, Ctrl+Break, the console closed, logoff, shutdown (on a thread of the system):
    /// the program ends, and the process with the handler's return. A service ignores a
    /// logoff (handled: the default handler would end the process).
    unsafe extern "system" fn on_console(kind: u32) -> i32 {
        if kind == CTRL_LOGOFF_EVENT && others_logoff() {
            return 1;
        }
        super::request();
        super::wait_ended(super::WAIT_AT_MOST);
        1
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_QUERYENDSESSION => 1,
            // the program ends before the message returns
            WM_ENDSESSION => {
                if wparam != 0 && !(lparam & ENDSESSION_LOGOFF != 0 && others_logoff()) {
                    super::request();
                    super::wait_ended(super::WAIT_AT_MOST);
                }
                0
            }
            // SAFETY: the window's own messages to the default procedure
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// A hidden top-level window (message-only windows get no WM_ENDSESSION) on a thread of
    /// its own, so that it can wait while the event loop ends the program.
    pub fn start() {
        // SAFETY: a handler that lives as long as the program
        unsafe {
            SetConsoleCtrlHandler(Some(on_console), 1);
        }
        let _ = std::thread::Builder::new().name("session".into()).spawn(|| {
            let class: Vec<u16> = super::CLASS.encode_utf16().chain([0]).collect();
            let title: Vec<u16> = [0].to_vec();
            // SAFETY: NUL-terminated strings that outlive the window; a plain message loop
            unsafe {
                let instance = GetModuleHandleW(std::ptr::null());
                let wc = WndClassW {
                    style: 0,
                    wnd_proc,
                    cls_extra: 0,
                    wnd_extra: 0,
                    instance,
                    icon: 0,
                    cursor: 0,
                    background: 0,
                    menu_name: std::ptr::null(),
                    class_name: class.as_ptr(),
                };
                if RegisterClassW(&wc) == 0 {
                    return;
                }
                let hwnd = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    title.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    instance,
                    std::ptr::null_mut(),
                );
                if hwnd == 0 {
                    return;
                }
                let mut msg = std::mem::zeroed::<Msg>();
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
    }
}

#[cfg(unix)]
mod sys {
    use std::sync::atomic::{AtomicI32, Ordering};

    const SIGNALS: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT];

    /// The end of the pipe the signal handler writes to.
    static WRITE_END: AtomicI32 = AtomicI32::new(-1);

    extern "C" fn on_signal(_: libc::c_int) {
        let fd = WRITE_END.load(Ordering::Relaxed);
        if fd >= 0 {
            let b = [1u8];
            // SAFETY: write(2) is async-signal-safe; one byte from a live buffer
            unsafe {
                libc::write(fd, b.as_ptr().cast(), 1);
            }
        }
    }

    pub fn start() {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: a valid array of two descriptors
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return;
        }
        WRITE_END.store(fds[1], Ordering::Relaxed);
        let read_end = fds[0];
        let started = std::thread::Builder::new().name("signals".into()).spawn(move || {
            let mut b = [0u8; 1];
            loop {
                // SAFETY: reads one byte into a live buffer
                let n = unsafe { libc::read(read_end, b.as_mut_ptr().cast(), 1) };
                if n == 1 {
                    break;
                }
                if n < 0
                    && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
                {
                    continue;
                }
                return;
            }
            // a second signal ends the process at once
            for s in SIGNALS {
                // SAFETY: restores the default action
                unsafe {
                    libc::signal(s, libc::SIG_DFL);
                }
            }
            super::request();
        });
        if started.is_err() {
            return;
        }
        let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        for s in SIGNALS {
            // SAFETY: the handler only writes to the pipe
            unsafe {
                libc::signal(s, handler);
            }
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod sys {
    pub fn start() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_request_wakes_and_waits_until_done() {
        let woken = Arc::new(AtomicUsize::new(0));
        let w = woken.clone();
        // the state alone, without the watcher of the system
        let _ = STATE.set(State {
            asked: AtomicBool::new(false),
            ended: Mutex::new(false),
            cv: Condvar::new(),
            wake: Box::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
                true
            }),
        });
        assert!(!take_asked());
        request();
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        assert!(take_asked());
        assert!(!take_asked(), "once");
        let waiter = std::thread::spawn(|| {
            let t = std::time::Instant::now();
            wait_ended(Duration::from_secs(10));
            t.elapsed()
        });
        std::thread::sleep(Duration::from_millis(50));
        done();
        assert!(waiter.join().unwrap() < Duration::from_secs(5));
    }
}
