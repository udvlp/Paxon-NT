//! Windows: window styles that Delphi's `TCustomForm.CreateParams` sets and winit does not.
//!
//! - A form without `biSystemMenu` gets no system menu (`WS_SYSMENU`), so that its title bar
//!   shows no buttons at all. Alt+F4 still closes the window as it does in Delphi:
//!   `DefWindowProc` sends `SC_CLOSE` without a system menu too.
//! - A `bsDialog` form gets `WS_EX_DLGMODALFRAME`, which keeps the icon out of its title bar.
//!
//! winit sets its own styles again when its window state changes; a subclass keeps the styles
//! through every change (`WM_STYLECHANGING`).

const GWL_EXSTYLE: i32 = -20;
const GWL_STYLE: i32 = -16;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
const WM_STYLECHANGING: u32 = 0x007C;
const WM_NCDESTROY: u32 = 0x0082;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
/// The id of the subclass (any number of our own).
const SUBCLASS_ID: usize = 0x5041_584E;
/// The subclass's data: which styles it keeps.
const NO_SYSMENU: usize = 1;
const MODAL_FRAME: usize = 2;

#[repr(C)]
struct StyleStruct {
    old: u32,
    new: u32,
}

type SubclassProc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32)
    -> i32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
}

/// `style` (`GWL_STYLE`) or `ex_style` (`GWL_EXSTYLE`) with the styles that `keep` asks for.
fn kept(keep: usize, index: i32, style: u32) -> u32 {
    match index {
        GWL_STYLE if keep & NO_SYSMENU != 0 => style & !WS_SYSMENU,
        GWL_EXSTYLE if keep & MODAL_FRAME != 0 => style | WS_EX_DLGMODALFRAME,
        _ => style,
    }
}

unsafe extern "system" fn keep_styles(
    hwnd: isize,
    msg: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    keep: usize,
) -> isize {
    // SAFETY: the messages come from Windows with their documented parameters; WM_STYLECHANGING
    // passes a STYLESTRUCT that may be changed.
    unsafe {
        if msg == WM_STYLECHANGING && lparam != 0 {
            let s = &mut *(lparam as *mut StyleStruct);
            s.new = kept(keep, wparam as i32, s.new);
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, keep_styles, SUBCLASS_ID);
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

/// Gives the window `hwnd` its styles for good: without a system menu if `no_sysmenu`, with a
/// dialog frame (no icon) if `modal_frame`.
pub(super) fn apply(hwnd: isize, no_sysmenu: bool, modal_frame: bool) {
    let keep = if no_sysmenu { NO_SYSMENU } else { 0 } | if modal_frame { MODAL_FRAME } else { 0 };
    if keep == 0 {
        return;
    }
    // SAFETY: `hwnd` is a window of this thread that exists (just made by winit); the
    // subclass procedure lives as long as the program.
    unsafe {
        SetWindowSubclass(hwnd, keep_styles, SUBCLASS_ID, keep);
        let mut changed = false;
        for index in [GWL_STYLE, GWL_EXSTYLE] {
            let style = GetWindowLongW(hwnd, index) as u32;
            let new = kept(keep, index, style);
            if new != style {
                SetWindowLongW(hwnd, index, new as i32);
                changed = true;
            }
        }
        if changed {
            SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}
