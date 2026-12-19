//! Windows: a window with its own title bar (`crate::titlebar`) keeps the system's frame
//! (resizing at the edges, snapping, the shadow, the animations, the window menu) and loses
//! only its caption: a subclass takes the caption into the client area (`WM_NCCALCSIZE`), so
//! the form draws there. Its hit test resizes at the top edge, which then lies inside the client
//! area, and answers `HTMAXBUTTON` over the bar's maximize button, which brings up Windows 11's
//! snap layouts; that button's mouse comes as non-client messages, which the subclass handles
//! itself (Windows would draw a button of its own otherwise).
//!
//! winit counts the caption when it sizes the window by its client area (`AdjustWindowRectEx`
//! with the window's styles): a size asked for grows by the caption's height ([`extra`]).

use std::cell::{Cell, RefCell};

const WM_NCDESTROY: u32 = 0x0082;
const WM_NCCALCSIZE: u32 = 0x0083;
const WM_NCHITTEST: u32 = 0x0084;
const WM_NCMOUSEMOVE: u32 = 0x00A0;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const WM_NCLBUTTONUP: u32 = 0x00A2;
const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
const WM_NCMOUSELEAVE: u32 = 0x02A2;
const HTCLIENT: isize = 1;
const HTMAXBUTTON: isize = 9;
const HTLEFT: isize = 10;
const HTRIGHT: isize = 11;
const HTTOP: isize = 12;
const HTTOPLEFT: isize = 13;
const HTTOPRIGHT: isize = 14;
const TME_LEAVE: u32 = 0x0002;
const TME_NONCLIENT: u32 = 0x0010;
const SW_MAXIMIZE: i32 = 3;
const SW_RESTORE: i32 = 9;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
/// The id of the subclass (any number of our own, not `sysmenu`'s).
const SUBCLASS_ID: usize = 0x5041_5843;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct NcCalcSizeParams {
    rgrc: [WinRect; 3],
    lppos: *mut std::ffi::c_void,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct TrackMouseEvent {
    cb_size: u32,
    flags: u32,
    hwnd: isize,
    hover_time: u32,
}

#[repr(C)]
struct OsVersionInfo {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    csd: [u16; 128],
}

type SubclassProc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn IsZoomed(hwnd: isize) -> i32;
    fn ScreenToClient(hwnd: isize, point: *mut Point) -> i32;
    fn TrackMouseEvent(tme: *mut TrackMouseEvent) -> i32;
    fn InvalidateRect(hwnd: isize, rect: *const WinRect, erase: i32) -> i32;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32)
    -> i32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
}

/// What the subclass knows of the window and tells the host.
#[derive(Default)]
struct State {
    /// The bar's maximize button in client pixels.
    max_button: Cell<WinRect>,
    /// The mouse is over it, and the left button went down on it.
    max_hot: Cell<bool>,
    max_down: Cell<bool>,
    /// How much higher the client area is than with the caption (physical pixels).
    extra: Cell<i32>,
    /// The width of the frame's sides, which the top edge resizes in as well.
    frame: Cell<i32>,
}

/// Whether a window can have its own title bar: from Windows 10 on, whose frame is invisible
/// apart from a line (and Windows 11's rounded corners); Windows 7's frame would stand around
/// the bar.
pub(super) fn supported() -> bool {
    let mut info = OsVersionInfo {
        size: std::mem::size_of::<OsVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        csd: [0; 128],
    };
    // SAFETY: `info` is an OSVERSIONINFOW with its size set.
    unsafe { RtlGetVersion(&mut info) == 0 && info.major >= 10 }
}

thread_local! {
    /// The windows with the subclass and its state's address (`GetWindowSubclass` is exported
    /// by name only from comctl32 6, which a program without a manifest does not load).
    static STATES: RefCell<Vec<(isize, usize)>> = const { RefCell::new(Vec::new()) };
}

/// The address of the subclass's state of the window, if it has the subclass.
fn address(hwnd: isize) -> Option<usize> {
    STATES.with_borrow(|s| s.iter().find(|&&(h, _)| h == hwnd).map(|&(_, a)| a))
}

/// The subclass's state of the window, if it has the subclass.
fn state<'a>(hwnd: isize) -> Option<&'a State> {
    // SAFETY: the address is the box `set` made, alive until the subclass is removed (which
    // takes it out of `STATES` first).
    address(hwnd).map(|a| unsafe { &*(a as *const State) })
}

/// Takes the caption of the window `hwnd` into its client area, or gives it back.
pub(super) fn set(hwnd: isize, on: bool) {
    if on == state(hwnd).is_some() {
        return;
    }
    // SAFETY: `hwnd` is a window of this thread; the state lives until the subclass is removed
    // (here or at WM_NCDESTROY).
    unsafe {
        if on {
            let data = Box::into_raw(Box::<State>::default()) as usize;
            STATES.with_borrow_mut(|s| s.push((hwnd, data)));
            SetWindowSubclass(hwnd, own_caption, SUBCLASS_ID, data);
        } else {
            remove(hwnd);
        }
        // the frame anew
        let flags = SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        SetWindowPos(hwnd, 0, 0, 0, 0, 0, flags);
    }
}

/// Removes the subclass and its state.
///
/// # Safety
/// `hwnd` is a window of this thread.
unsafe fn remove(hwnd: isize) {
    let Some(data) = address(hwnd) else { return };
    STATES.with_borrow_mut(|s| s.retain(|&(h, _)| h != hwnd));
    // SAFETY: the pointer is the box `set` made, removed together with the subclass.
    unsafe {
        RemoveWindowSubclass(hwnd, own_caption, SUBCLASS_ID);
        drop(Box::from_raw(data as *mut State));
    }
}

/// The bar's maximize button (client pixels), or none.
pub(super) fn set_max_button(hwnd: isize, r: Option<crate::bitmap::Rect>) {
    if let Some(s) = state(hwnd) {
        let r = r.map_or(WinRect::default(), |r| WinRect {
            left: r.x,
            top: r.y,
            right: r.right(),
            bottom: r.bottom(),
        });
        s.max_button.set(r);
    }
}

/// Whether the mouse is over the maximize button, and whether it is held down on it.
pub(super) fn max_state(hwnd: isize) -> (bool, bool) {
    state(hwnd).map_or((false, false), |s| (s.max_hot.get(), s.max_down.get()))
}

/// How much higher the client area is than winit counts it (the caption's height).
pub(super) fn extra(hwnd: isize) -> u32 {
    state(hwnd).map_or(0, |s| s.extra.get().max(0) as u32)
}

unsafe extern "system" fn own_caption(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    data: usize,
) -> isize {
    // SAFETY: the messages come from Windows with their documented parameters; `data` is the
    // state `set` made, alive until the subclass is removed.
    unsafe {
        let s = &*(data as *const State);
        let redraw = || {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        };
        match msg {
            WM_NCCALCSIZE if wparam != 0 => {
                let params = &mut *(lparam as *mut NcCalcSizeParams);
                let (top, left) = (params.rgrc[0].top, params.rgrc[0].left);
                let result = DefSubclassProc(hwnd, msg, wparam, lparam);
                let with_caption = params.rgrc[0].top;
                // maximized, the window reaches beyond the monitor by its frame: that much
                // stays outside at the top as well
                let frame = params.rgrc[0].left - left;
                s.frame.set(frame);
                let new_top = if IsZoomed(hwnd) != 0 { top + frame } else { top };
                params.rgrc[0].top = new_top;
                s.extra.set(with_caption - new_top);
                return result;
            }
            WM_NCHITTEST => {
                let hit = DefSubclassProc(hwnd, msg, wparam, lparam);
                if !matches!(hit, HTCLIENT | HTLEFT | HTRIGHT) {
                    return hit;
                }
                let mut p =
                    Point { x: (lparam & 0xFFFF) as i16 as i32, y: (lparam >> 16) as i16 as i32 };
                ScreenToClient(hwnd, &mut p);
                // the top edge resizes as the frame's other edges do
                if IsZoomed(hwnd) == 0 && p.y < s.frame.get() {
                    return match hit {
                        HTLEFT => HTTOPLEFT,
                        HTRIGHT => HTTOPRIGHT,
                        _ => HTTOP,
                    };
                }
                let b = s.max_button.get();
                if hit == HTCLIENT
                    && p.x >= b.left
                    && p.x < b.right
                    && p.y >= b.top
                    && p.y < b.bottom
                {
                    return HTMAXBUTTON;
                }
                return hit;
            }
            WM_NCMOUSEMOVE => {
                let over = wparam as isize == HTMAXBUTTON;
                if over != s.max_hot.get() {
                    s.max_hot.set(over);
                    if !over {
                        s.max_down.set(false);
                    }
                    redraw();
                }
                if over {
                    let mut tme = TrackMouseEvent {
                        cb_size: std::mem::size_of::<TrackMouseEvent>() as u32,
                        flags: TME_LEAVE | TME_NONCLIENT,
                        hwnd,
                        hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    return 0;
                }
            }
            WM_NCMOUSELEAVE => {
                if s.max_hot.replace(false) | s.max_down.replace(false) {
                    redraw();
                }
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam as isize == HTMAXBUTTON => {
                s.max_down.set(true);
                redraw();
                return 0;
            }
            WM_NCLBUTTONUP if wparam as isize == HTMAXBUTTON => {
                if s.max_down.replace(false) {
                    ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
                }
                redraw();
                return 0;
            }
            WM_NCDESTROY => {
                let result = DefSubclassProc(hwnd, msg, wparam, lparam);
                remove(hwnd);
                return result;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}
