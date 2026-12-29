//! The notification area of Windows: an icon with a notification, there until the user has seen
//! it.

use std::cell::RefCell;
use std::os::windows::ffi::OsStrExt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON,
    NIIF_NOSOUND, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK,
    NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, GetMessageW,
    HICON, HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassW, WM_APP, WM_CLOSE,
    WM_DESTROY, WNDCLASSW,
};

use super::{Clicked, Note};

/// Something was asked for ([`Ask`]).
const ASKED: u32 = WM_APP + 1;
/// Something has happened to the icon.
const ICON: u32 = WM_APP + 2;

enum Ask {
    Show(Note),
    Clear,
}

/// The thread with the window the icon reports to.
pub struct Shown {
    /// The window's handle; None: Windows gave none.
    window: Option<isize>,
    asks: Sender<Ask>,
    thread: Option<JoinHandle<()>>,
}

impl Shown {
    pub fn new(clicked: Clicked) -> Shown {
        let (asks, asked) = channel();
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || run(asked, clicked, &tx))
            .ok();
        let window = rx.recv().ok().flatten();
        Shown { window, asks, thread }
    }

    fn ask(&self, a: Ask) {
        if self.asks.send(a).is_ok() {
            self.post(ASKED);
        }
    }

    fn post(&self, message: u32) {
        if let Some(w) = self.window {
            // SAFETY: posting to a window that is gone fails; the message carries no pointer
            unsafe { PostMessageW(w as HWND, message, 0, 0) };
        }
    }

    pub fn show(&mut self, note: Note) {
        self.ask(Ask::Show(note));
    }

    pub fn clear(&mut self) {
        self.ask(Ask::Clear);
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // the icon goes with its window
        self.post(WM_CLOSE);
        if self.window.is_some()
            && let Some(t) = self.thread.take()
        {
            let _ = t.join();
        }
    }
}

/// What the window's procedure works with.
struct Icon {
    asked: Receiver<Ask>,
    clicked: Clicked,
    small: HICON,
    large: HICON,
    /// The icon is there, for this channel.
    shown: Option<usize>,
}

thread_local! {
    static STATE: RefCell<Option<Icon>> = const { RefCell::new(None) };
}

/// The thread: a window that only takes messages, and its messages.
fn run(asked: Receiver<Ask>, clicked: Clicked, window: &Sender<Option<isize>>) {
    let name = wide("PaxonNotifications");
    let (large, small) = program_icons();
    STATE.set(Some(Icon { asked, clicked, small, large, shown: None }));
    // SAFETY: the class name and the class outlive the calls, the procedure has the signature
    // asked for; a class registered already is used as it is
    let hwnd = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    let _ = window.send((!hwnd.is_null()).then_some(hwnd as isize));
    if !hwnd.is_null() {
        // SAFETY: `msg` is written by GetMessageW before it is read
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }
    STATE.set(None);
    for icon in [large, small] {
        if !icon.is_null() {
            // SAFETY: the icon came from ExtractIconExW and nothing shows it any more
            unsafe { DestroyIcon(icon) };
        }
    }
}

/// The program's icon, large and small; null without one.
fn program_icons() -> (HICON, HICON) {
    let (mut large, mut small) = (std::ptr::null_mut(), std::ptr::null_mut());
    if let Ok(exe) = std::env::current_exe() {
        let path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the path ends in NUL, there is room for one icon of each size
        unsafe { ExtractIconExW(path.as_ptr(), 0, &mut large, &mut small, 1) };
    }
    (large, small)
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        ASKED => {
            with_icon(|i| {
                while let Ok(a) = i.asked.try_recv() {
                    match a {
                        Ask::Show(note) => i.show(hwnd, &note),
                        Ask::Clear => i.remove(hwnd),
                    }
                }
            });
            0
        }
        ICON => {
            // (version 4: the event in the low word)
            let event = (l & 0xFFFF) as u32;
            if matches!(event, NIN_BALLOONUSERCLICK | NIN_SELECT)
                && let Some((clicked, channel)) =
                    with_icon(|i| i.shown.map(|c| (i.clicked.clone(), c))).flatten()
            {
                clicked(channel);
            }
            0
        }
        WM_CLOSE => {
            with_icon(|i| i.remove(hwnd));
            // SAFETY: the window belongs to this thread
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: the message as it came
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

fn with_icon<T>(f: impl FnOnce(&mut Icon) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

impl Icon {
    fn show(&mut self, hwnd: HWND, note: &Note) {
        let mut d = data(hwnd);
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = ICON;
        d.hIcon = self.small;
        d.szTip = field(&format!("Paxon: {}", note.title));
        let mut icon = d;
        let add = || {
            // SAFETY: `icon` has its size, its text ends in NUL
            unsafe {
                Shell_NotifyIconW(NIM_ADD, &icon);
                icon.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &icon);
            }
        };
        d.uFlags |= NIF_INFO;
        // the program plays sounds of its own
        d.dwInfoFlags = NIIF_NOSOUND;
        if !self.large.is_null() {
            d.dwInfoFlags |= NIIF_USER | NIIF_LARGE_ICON;
            d.hBalloonIcon = self.large;
        }
        d.szInfoTitle = field(&note.title);
        // (without a text nothing would show)
        d.szInfo = field(if note.text.is_empty() { " " } else { &note.text });
        // SAFETY: `d` has its size, its texts end in NUL
        let change = || unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) != 0 };
        self.shown = shows(self.shown.is_some(), add, change).then_some(note.channel);
    }

    fn remove(&mut self, hwnd: HWND) {
        if self.shown.take().is_some() {
            // SAFETY: `data` has its size and names the icon
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
        }
    }
}

/// Shows a notification with `change`, after `add` unless the icon is `there` (it may be gone
/// all the same: Explorer has started again); false if that did not work.
fn shows(there: bool, add: impl FnOnce(), change: impl Fn() -> bool) -> bool {
    if there && change() {
        return true;
    }
    add();
    change()
}

/// What names the icon.
fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: a structure of numbers, handles and texts, all of which may be zero
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

/// `text` as a field of `N` units, cut to fit it with its NUL, no character halved. (Not
/// written into the field itself: the structure is packed on 32-bit Windows, so there is no
/// reference to its fields.)
fn field<const N: usize>(text: &str) -> [u16; N] {
    let mut field = [0; N];
    let mut n = 0;
    for c in text.chars() {
        if n + c.len_utf16() >= N {
            break;
        }
        n += c.encode_utf16(&mut field[n..]).len();
    }
    field
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn texts_are_cut_to_their_field() {
        assert_eq!(field("ab"), [97, 98, 0, 0]);
        assert_eq!(field("abcdef"), [97, 98, 99, 0]);
        // a character of two units goes whole or not at all
        assert_eq!(field("ab\u{1F4FB}"), [97, 98, 0, 0]);
    }

    /// When Explorer starts again the icon is gone: it is added anew with the notification.
    #[test]
    fn an_icon_that_has_gone_is_added_again() {
        for (icon_there, taken_for_there, adds) in
            [(false, false, 1), (true, true, 0), (false, true, 1), (true, false, 1)]
        {
            let (there, added) = (Cell::new(icon_there), Cell::new(0));
            let add = || {
                there.set(true);
                added.set(added.get() + 1);
            };
            assert!(shows(taken_for_there, add, || there.get()));
            assert_eq!(added.get(), adds);
        }
        // no Explorer at all
        assert!(!shows(true, || {}, || false));
    }
}
