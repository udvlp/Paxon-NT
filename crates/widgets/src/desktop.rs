//! What the windows need on Linux and macOS beyond winit: dialogs that belong to their owner
//! on X11, and where the mouse is while something is dragged over a window (the window gets
//! no mouse moves then, and winit tells where a drag is only when it moves).

#[cfg(all(unix, not(target_os = "macos")))]
mod x11 {
    use std::os::raw::{c_int, c_uint, c_ulong};

    use winit::dpi::PhysicalPosition;
    use winit::raw_window_handle::{
        HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    use winit::window::Window;
    use x11_dl::xlib::{Display, Xlib};

    std::thread_local! {
        /// libX11, loaded once per thread (the windows' thread).
        static XLIB: Option<Xlib> = Xlib::open().ok();
    }

    /// winit's Xlib connection and the X window of `w`; None on Wayland.
    fn ids(w: &dyn Window) -> Option<(*mut Display, c_ulong)> {
        let RawDisplayHandle::Xlib(d) = w.display_handle().ok()?.as_raw() else { return None };
        let window = match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => h.window,
            RawWindowHandle::Xcb(h) => c_ulong::from(h.window.get()),
            _ => return None,
        };
        Some((d.display?.as_ptr().cast(), window))
    }

    /// Makes `w` transient for `owner` (`WM_TRANSIENT_FOR`): the window manager keeps it above
    /// its owner and gives it no taskbar entry of its own.
    pub fn transient_for(w: &dyn Window, owner: &dyn Window) {
        let (Some((display, child)), Some((_, parent))) = (ids(w), ids(owner)) else { return };
        XLIB.with(|xlib| {
            let Some(xlib) = xlib else { return };
            // SAFETY: the display is winit's open connection and both windows exist on it.
            unsafe {
                (xlib.XSetTransientForHint)(display, child, parent);
                (xlib.XFlush)(display);
            }
        });
    }

    /// The mouse position relative to the client area of `w` (physical pixels), asked of the
    /// X server: right also while another program drags something over the window.
    pub fn pointer_in(w: &dyn Window) -> Option<PhysicalPosition<f64>> {
        let (display, window) = ids(w)?;
        XLIB.with(|xlib| {
            let xlib = xlib.as_ref()?;
            let (mut root, mut child): (c_ulong, c_ulong) = (0, 0);
            let (mut root_x, mut root_y, mut x, mut y): (c_int, c_int, c_int, c_int) = (0, 0, 0, 0);
            let mut mask: c_uint = 0;
            // SAFETY: the display is winit's open connection, the window exists on it, and all
            // out pointers are valid.
            let same_screen = unsafe {
                (xlib.XQueryPointer)(
                    display,
                    window,
                    &mut root,
                    &mut child,
                    &mut root_x,
                    &mut root_y,
                    &mut x,
                    &mut y,
                    &mut mask,
                )
            };
            (same_screen != 0).then(|| PhysicalPosition::new(x as f64, y as f64))
        })
    }
}

// Makes a dialog belong to its owner where winit cannot: on X11 transient for it. Nothing
// elsewhere (macOS makes it a child window when it is created; Wayland offers no parent
// through winit).
#[cfg(all(unix, not(target_os = "macos")))]
pub use x11::transient_for as set_owner;

#[cfg(not(all(unix, not(target_os = "macos"))))]
pub fn set_owner(_w: &dyn winit::window::Window, _owner: &dyn winit::window::Window) {}

// The mouse position relative to the client area of a window (physical pixels), also while
// something is dragged over it; None where it cannot be asked for (Wayland).
#[cfg(all(unix, not(target_os = "macos")))]
pub use x11::pointer_in;

#[cfg(target_os = "macos")]
pub use macos::pointer_in;

#[cfg(not(unix))]
pub fn pointer_in(_w: &dyn winit::window::Window) -> Option<winit::dpi::PhysicalPosition<f64>> {
    None
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    use winit::dpi::PhysicalPosition;
    use winit::window::Window;

    #[repr(C)]
    struct CgPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *const c_void) -> CgPoint;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    /// The mouse position relative to the client area of `w` (physical pixels): Quartz gives
    /// it in points from the top left corner of the main display, as winit's window positions.
    pub fn pointer_in(w: &dyn Window) -> Option<PhysicalPosition<f64>> {
        // SAFETY: an event made without a source only carries the current mouse position; it
        // is released after reading it.
        let p = unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            p
        };
        // the client area's top left corner on the screen
        let (outer, inset) = (w.outer_position().ok()?, w.surface_position());
        let origin = PhysicalPosition::new(outer.x + inset.x, outer.y + inset.y);
        let k = w.scale_factor();
        Some(PhysicalPosition::new(p.x * k - origin.x as f64, p.y * k - origin.y as f64))
    }
}
