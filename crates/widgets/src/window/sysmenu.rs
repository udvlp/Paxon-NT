//! Windows: window styles that Delphi's `TCustomForm.CreateParams` sets and winit does not, and
//! the owner of a window.
//!
//! - A form without `biSystemMenu` gets no system menu (`WS_SYSMENU`), so that its title bar
//!   shows no buttons at all. Alt+F4 still closes the window as it does in Delphi:
//!   `DefWindowProc` sends `SC_CLOSE` without a system menu too.
//! - A `bsDialog` form gets `WS_EX_DLGMODALFRAME`, which keeps the icon out of its title bar.
//! - An owned window (a dialog, a form opened by another) is owned by its owner's window: it
//!   stays above it, is hidden while it is minimised and has no button on the task bar. winit
//!   0.31 makes a window it is given an owner for (`with_owner_window`) a popup without a title
//!   bar, frame or activation, so the window is made without an owner and gets it here, before
//!   it is shown. It keeps the styles winit 0.30 gave an owned window: `WS_POPUP` along with
//!   the title bar and frame, and no `WS_EX_APPWINDOW` (a button on the task bar).
//!
//! winit sets its own styles again when its window state changes; a subclass keeps the styles
//! through every change (`WM_STYLECHANGING`).

const GWL_EXSTYLE: i32 = -20;
const GWL_STYLE: i32 = -16;
const GWLP_HWNDPARENT: i32 = -8;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
const WS_EX_APPWINDOW: u32 = 0x0004_0000;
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
const OWNED: usize = 4;

#[repr(C)]
struct StyleStruct {
    old: u32,
    new: u32,
}

type SubclassProc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;

const WM_SETICON: u32 = 0x0080;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const IMAGE_ICON: u32 = 1;
const LR_SHARED: u32 = 0x8000;
const SM_CXICON: i32 = 11;
const SM_CYICON: i32 = 12;
const SM_CXSMICON: i32 = 49;
const SM_CYSMICON: i32 = 50;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn LoadImageW(module: isize, name: *const u16, kind: u32, cx: i32, cy: i32, load: u32)
    -> isize;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
    #[cfg(target_pointer_width = "64")]
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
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
        GWL_STYLE => {
            let style = if keep & NO_SYSMENU != 0 { style & !WS_SYSMENU } else { style };
            if keep & OWNED != 0 { style | WS_POPUP } else { style }
        }
        GWL_EXSTYLE => {
            let style = if keep & MODAL_FRAME != 0 { style | WS_EX_DLGMODALFRAME } else { style };
            if keep & OWNED != 0 { style & !WS_EX_APPWINDOW } else { style }
        }
        _ => style,
    }
}

/// Makes `owner` the owner of the window `hwnd` (`GWLP_HWNDPARENT`, which for a top-level
/// window is its owner).
///
/// # Safety
/// Both windows exist.
unsafe fn set_owner(hwnd: isize, owner: isize) {
    // SAFETY: as the caller promises
    unsafe {
        #[cfg(target_pointer_width = "64")]
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner);
        #[cfg(not(target_pointer_width = "64"))]
        SetWindowLongW(hwnd, GWLP_HWNDPARENT, owner as i32);
    }
}

/// The Windows attributes of a new window: winit is given no owner (see the module), and an
/// owned window does not ask the task bar for a button (winit's `ITaskbarList::AddTab`, also
/// again when Explorer restarts).
pub(super) fn attributes(owned: bool) -> winit::platform::windows::WindowAttributesWindows {
    winit::platform::windows::WindowAttributesWindows::default().with_skip_taskbar(owned)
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

/// Gives the window `hwnd`, made with `attributes` and not shown yet, its owner `owner` and its
/// styles for good: without a system menu if `no_sysmenu`, with a dialog frame (no icon) if
/// `modal_frame`, off the task bar if it has an owner.
pub(super) fn apply(hwnd: isize, owner: Option<isize>, no_sysmenu: bool, modal_frame: bool) {
    let keep = if no_sysmenu { NO_SYSMENU } else { 0 }
        | if modal_frame { MODAL_FRAME } else { 0 }
        | if owner.is_some() { OWNED } else { 0 };
    if keep == 0 {
        return;
    }
    // SAFETY: `hwnd` is a window of this thread that exists (just made by winit), `owner` one
    // that exists; the subclass procedure lives as long as the program.
    unsafe {
        if let Some(owner) = owner {
            set_owner(hwnd, owner);
        }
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

/// Gives the window `hwnd` the program's icon in its title bar and in Alt+Tab: icon resource 1
/// of the executable (paxon's build.rs). winit would look for it in the module it is part of,
/// which in the packages for Windows is the shared library `paxon_nt.dll`, without icons.
/// Nothing where the executable has none.
pub(super) fn set_icon(hwnd: isize) {
    // SAFETY: `hwnd` is a window of this thread that exists; the module of the executable stays
    // loaded; the resource is named by its number (MAKEINTRESOURCE); a shared icon is not
    // destroyed.
    unsafe {
        let exe = GetModuleHandleW(std::ptr::null());
        for (kind, cx, cy) in
            [(ICON_SMALL, SM_CXSMICON, SM_CYSMICON), (ICON_BIG, SM_CXICON, SM_CYICON)]
        {
            let (w, h) = (GetSystemMetrics(cx), GetSystemMetrics(cy));
            let id = std::ptr::without_provenance::<u16>(1);
            let icon = LoadImageW(exe, id, IMAGE_ICON, w, h, LR_SHARED);
            if icon != 0 {
                SendMessageW(hwnd, WM_SETICON, kind, icon);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Real windows: the only event loop of the test program (winit makes one per process).

    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::platform::windows::EventLoopBuilderExtWindows;
    use winit::window::{WindowAttributes, WindowId};

    const GW_OWNER: u32 = 4;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SIZEBOX: u32 = 0x0004_0000;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindow(hwnd: isize, cmd: u32) -> isize;
    }

    /// (style, extended style, owner) of a window.
    type Styles = (u32, u32, isize);

    fn styles(hwnd: isize) -> Styles {
        // SAFETY: `hwnd` is a window that exists.
        unsafe {
            (
                GetWindowLongW(hwnd, GWL_STYLE) as u32,
                GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
                GetWindow(hwnd, GW_OWNER),
            )
        }
    }

    #[derive(Default)]
    struct Found {
        owner: isize,
        /// The dialog's styles as made, and after winit has set its styles again.
        made: Option<Styles>,
        changed: Option<Styles>,
        error: Option<String>,
    }

    struct App(Rc<RefCell<Found>>);

    impl App {
        fn open(&self, el: &dyn ActiveEventLoop) -> Result<(), String> {
            let attrs = |owned: bool| {
                WindowAttributes::default()
                    .with_visible(false)
                    .with_resizable(false)
                    .with_platform_attributes(Box::new(attributes(owned)))
            };
            let main = el.create_window(attrs(false)).map_err(|e| e.to_string())?;
            let dialog = el.create_window(attrs(true)).map_err(|e| e.to_string())?;
            let main_hwnd = super::super::placement::hwnd(&*main).ok_or("no HWND")?;
            let hwnd = super::super::placement::hwnd(&*dialog).ok_or("no HWND")?;
            apply(hwnd, Some(main_hwnd), true, true);
            let made = styles(hwnd);
            // winit sets all its styles again
            dialog.set_resizable(true);
            let mut found = self.0.borrow_mut();
            found.owner = main_hwnd;
            found.made = Some(made);
            found.changed = Some(styles(hwnd));
            Ok(())
        }
    }

    impl ApplicationHandler for App {
        fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
            if let Err(e) = self.open(el) {
                self.0.borrow_mut().error = Some(e);
            }
            el.exit();
        }

        fn window_event(&mut self, _el: &dyn ActiveEventLoop, _id: WindowId, _e: WindowEvent) {}
    }

    /// An owned window keeps its title bar and frame (winit 0.31 would make it a popup without
    /// them), has its owner, stays off the task bar and keeps the styles of `apply`.
    #[test]
    fn owned_window_is_a_framed_window_of_its_owner() {
        let event_loop = EventLoop::builder().with_any_thread(true).build().expect("event loop");
        let found = Rc::new(RefCell::new(Found::default()));
        event_loop.run_app(Box::new(App(found.clone()))).expect("run");
        let found = found.borrow();
        assert_eq!(found.error, None);
        let (made, changed) = (found.made.expect("made"), found.changed.expect("changed"));
        for (style, ex, owner) in [made, changed] {
            assert_eq!(owner, found.owner, "owner");
            // as with winit 0.30: a popup with a title bar
            assert_eq!(style & (WS_CAPTION | WS_POPUP), WS_CAPTION | WS_POPUP, "{style:#x}");
            assert_eq!(style & WS_SYSMENU, 0, "{style:#x}");
            assert_eq!(ex & (WS_EX_APPWINDOW | WS_EX_NOACTIVATE), 0, "{ex:#x}");
            assert_eq!(ex & WS_EX_DLGMODALFRAME, WS_EX_DLGMODALFRAME, "{ex:#x}");
        }
        assert_eq!(made.0 & WS_SIZEBOX, 0);
        assert_eq!(changed.0 & WS_SIZEBOX, WS_SIZEBOX);
    }
}
