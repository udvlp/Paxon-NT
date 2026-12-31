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

    use crate::scale::FactorSource;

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

    /// The property `prop` of `window` as bytes (format 8), None without one.
    ///
    /// # Safety
    /// `display` is winit's open connection (whose error handler only logs errors).
    unsafe fn property(
        xlib: &Xlib,
        display: *mut Display,
        window: c_ulong,
        prop: c_ulong,
    ) -> Option<Vec<u8>> {
        let (mut ty, mut format, mut items, mut after): (c_ulong, c_int, c_ulong, c_ulong) =
            (0, 0, 0, 0);
        let mut data: *mut std::os::raw::c_uchar = std::ptr::null_mut();
        // SAFETY: as the caller promises; all out pointers are valid. AnyPropertyType: 0.
        let status = unsafe {
            (xlib.XGetWindowProperty)(
                display,
                window,
                prop,
                0,
                1 << 20,
                0,
                0,
                &mut ty,
                &mut format,
                &mut items,
                &mut after,
                &mut data,
            )
        };
        if data.is_null() {
            return None;
        }
        // SAFETY: Xlib returned `items` items of `format` bits (8 here) at `data`, which is
        // freed right after the copy
        let bytes = (status == 0 && format == 8)
            .then(|| unsafe { std::slice::from_raw_parts(data, items as usize) }.to_vec());
        unsafe { (xlib.XFree)(data.cast()) };
        bytes
    }

    /// Where winit's scale factor comes from on X11: `WINIT_X11_SCALE_FACTOR`, `Xft.dpi`
    /// (XSETTINGS' `Xft/DPI`, else `Xft.dpi` of the X resources) or the monitor's size
    /// (winit-x11's `util/randr.rs`). None on Wayland.
    pub fn factor_source<D: HasDisplayHandle + ?Sized>(d: &D, factor: f64) -> Option<FactorSource> {
        let RawDisplayHandle::Xlib(h) = d.display_handle().ok()?.as_raw() else { return None };
        let display: *mut Display = h.display?.as_ptr().cast();
        let env = std::env::var("WINIT_X11_SCALE_FACTOR").ok();
        // with the variable set, it decides
        let decided = env.as_deref().is_some_and(|e| !e.trim().is_empty());
        let font_dpi = !decided
            && XLIB.with(|xlib| {
                let Some(xlib) = xlib else { return false };
                // SAFETY: the display is winit's open connection; the names are C strings.
                unsafe {
                    let screen = (xlib.XDefaultScreen)(display);
                    let name = std::ffi::CString::new(format!("_XSETTINGS_S{screen}")).ok();
                    let selection = name.map_or(0, |n| (xlib.XInternAtom)(display, n.as_ptr(), 0));
                    let owner = if selection == 0 {
                        0
                    } else {
                        (xlib.XGetSelectionOwner)(display, selection)
                    };
                    let settings = (xlib.XInternAtom)(display, c"_XSETTINGS_SETTINGS".as_ptr(), 0);
                    let in_settings = owner != 0
                        && property(xlib, display, owner, settings)
                            .is_some_and(|data| super::xft::settings_have_dpi(&data));
                    // RESOURCE_MANAGER (atom 23) of the first screen, which x11rb reads
                    let root = (xlib.XRootWindow)(display, 0);
                    in_settings
                        || match property(xlib, display, root, 23) {
                            Some(data) => {
                                super::xft::resources_have_dpi(&String::from_utf8_lossy(&data))
                            }
                            None => std::env::var_os("HOME")
                                .and_then(|h| {
                                    std::fs::read_to_string(
                                        std::path::Path::new(&h).join(".Xdefaults"),
                                    )
                                    .ok()
                                })
                                .is_some_and(|t| super::xft::resources_have_dpi(&t)),
                        }
                }
            });
        Some(FactorSource::x11(env.as_deref(), font_dpi, factor))
    }

    /// The size of the part of the X screen that the monitor `crtc` shows, turned as its picture
    /// is. None on Wayland, or without the RandR library.
    pub fn monitor_size<D: HasDisplayHandle + ?Sized>(d: &D, crtc: u64) -> Option<(i32, i32)> {
        let RawDisplayHandle::Xlib(h) = d.display_handle().ok()?.as_raw() else { return None };
        let display: *mut Display = h.display?.as_ptr().cast();
        let randr = x11_dl::xrandr::Xrandr::open().ok()?;
        XLIB.with(|xlib| {
            let xlib = xlib.as_ref()?;
            // SAFETY: the display is winit's open connection; what the library returns is checked
            // for null, only read, and freed once.
            unsafe {
                let root = (xlib.XDefaultRootWindow)(display);
                let resources = (randr.XRRGetScreenResourcesCurrent)(display, root);
                if resources.is_null() {
                    return None;
                }
                let info = (randr.XRRGetCrtcInfo)(display, resources, crtc as c_ulong);
                let size = (!info.is_null()).then(|| {
                    let size = ((*info).width as i32, (*info).height as i32);
                    (randr.XRRFreeCrtcInfo)(info);
                    size
                });
                (randr.XRRFreeScreenResources)(resources);
                size.filter(|&(w, h)| w > 0 && h > 0)
            }
        })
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

/// Whether X11 has a font resolution where winit-x11 looks for one (pure, so tested
/// everywhere).
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
mod xft {
    /// Whether the XSETTINGS data (the `_XSETTINGS_SETTINGS` property) hold an integer
    /// `Xft/DPI`, read as winit-x11's `xsettings.rs` does.
    pub fn settings_have_dpi(data: &[u8]) -> bool {
        let Some(&order) = data.first() else { return false };
        let big = match order {
            b'B' => true,
            b'l' => false,
            _ => cfg!(target_endian = "big"),
        };
        let mut at: usize = 8;
        let mut take = |n: usize| {
            let part = data.get(at..at.checked_add(n)?)?;
            at += n;
            Some(part)
        };
        let int = |b: &[u8]| {
            let b: [u8; 4] = b.try_into().unwrap_or_default();
            if big { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) }
        };
        let pad = |n: usize| (4 - n % 4) % 4;
        let Some(count) = take(4).map(int) else { return false };
        for _ in 0..count.max(0) {
            let Some(head) = take(4) else { return false };
            let ty = head[0];
            let len = if big {
                u16::from_be_bytes([head[2], head[3]])
            } else {
                u16::from_le_bytes([head[2], head[3]])
            } as usize;
            let Some(name) = take(len) else { return false };
            // the name's padding and the serial number
            if take(pad(len) + 4).is_none() {
                return false;
            }
            // winit takes the first setting of that name (an integer, else none)
            if name == b"Xft/DPI" {
                return ty == 0 && take(4).is_some();
            }
            let skipped = match ty {
                0 => take(4).is_some(),
                1 => take(4).map(int).is_some_and(|n| {
                    let n = n.max(0) as usize;
                    take(n + pad(n)).is_some()
                }),
                2 => take(8).is_some(),
                _ => false,
            };
            if !skipped {
                return false;
            }
        }
        false
    }

    /// Whether X resources (`RESOURCE_MANAGER`, `~/.Xdefaults`) give `Xft.dpi` a number:
    /// `Xft.dpi: 120`, also through `*` and `?` (`*dpi: 120`).
    pub fn resources_have_dpi(text: &str) -> bool {
        text.lines().any(|line| {
            let line = line.trim_start();
            if line.starts_with('!') || line.starts_with('#') {
                return false;
            }
            let Some((key, value)) = line.split_once(':') else { return false };
            matches_xft_dpi(key.trim()) && value.trim().parse::<f64>().is_ok()
        })
    }

    /// Whether the resource name `key` matches `Xft.dpi` (`.` binds tightly, `*` loosely,
    /// `?` stands for one component).
    fn matches_xft_dpi(key: &str) -> bool {
        // components with whether a loose binding goes before them
        let mut parts: Vec<(bool, &str)> = Vec::new();
        let mut loose = false;
        let mut start = 0;
        for (i, c) in key.char_indices().chain([(key.len(), '.')]) {
            if c == '.' || c == '*' {
                if i > start {
                    parts.push((loose, &key[start..i]));
                    loose = false;
                }
                loose |= c == '*';
                start = i + 1;
            }
        }
        fn fits(parts: &[(bool, &str)], query: &[&str]) -> bool {
            match (parts.split_first(), query.split_first()) {
                (None, None) => true,
                (None, Some(_)) | (Some(_), None) => false,
                (Some((&(loose, name), rest)), Some((&q, qrest))) => {
                    ((name == "?" || name == q) && fits(rest, qrest))
                        || (loose && fits(parts, qrest))
                }
            }
        }
        fits(&parts, &["Xft", "dpi"])
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// XSETTINGS data with the settings `(type, name, value bytes)`.
        fn settings(big: bool, list: &[(u8, &str, Vec<u8>)]) -> Vec<u8> {
            let int = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
            let mut d = vec![if big { b'B' } else { b'l' }, 0, 0, 0];
            d.extend(int(7));
            d.extend(int(list.len() as u32));
            for (ty, name, value) in list {
                d.extend([*ty, 0]);
                let len = name.len() as u16;
                d.extend(if big { len.to_be_bytes() } else { len.to_le_bytes() });
                d.extend(name.as_bytes());
                d.resize(d.len().next_multiple_of(4), 0);
                d.extend(int(1));
                d.extend(value);
            }
            d
        }

        #[test]
        fn xsettings() {
            let dpi = |big: bool, v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
            for big in [false, true] {
                let string = |s: &str| {
                    let mut v = dpi(big, s.len() as u32).to_vec();
                    v.extend(s.as_bytes());
                    v.resize(v.len().next_multiple_of(4), 0);
                    v
                };
                let theme = (1, "Net/ThemeName", string("Adwaita"));
                let color = (2, "Gtk/Color", vec![0; 8]);
                let scale = (0, "Gdk/WindowScalingFactor", dpi(big, 1).to_vec());
                let xft = (0, "Xft/DPI", dpi(big, 120 * 1024).to_vec());
                let with = settings(big, &[theme.clone(), color, scale.clone(), xft]);
                assert!(settings_have_dpi(&with));
                assert!(!settings_have_dpi(&settings(big, &[theme.clone(), scale])));
                // a string of that name is none; cut short is none
                let wrong = settings(big, &[theme, (1, "Xft/DPI", string("120"))]);
                assert!(!settings_have_dpi(&wrong));
                assert!(!settings_have_dpi(&with[..with.len() - 2]));
            }
            assert!(!settings_have_dpi(&[]));
            assert!(!settings_have_dpi(b"l\0\0\0"));
        }

        #[test]
        fn resources() {
            for yes in [
                "Xft.dpi:\t120\n",
                "Xft.antialias: 1\nXft.dpi: 105.6",
                "*dpi: 96",
                "*.dpi: 96",
                "Xft*dpi: 96",
                "?.dpi: 96",
                "*Xft.dpi: 96",
                "*Xft*dpi: 96",
            ] {
                assert!(resources_have_dpi(yes), "{yes:?}");
            }
            for no in [
                "",
                "Xft.antialias: 1",
                "! Xft.dpi: 120",
                "Xft.dpi: lots",
                "Xft.dpi:",
                "Xcursor.dpi: 120",
                "Xft.dpi.x: 120",
                "Emacs.Xft.dpi: 120",
                "Xftdpi: 120",
            ] {
                assert!(!resources_have_dpi(no), "{no:?}");
            }
        }
    }
}

/// Where winit's scale factor `factor` of `d` (a window or the event loop) comes from:
/// X11 knows several ways ([`FactorSource::x11`]); everywhere else it is the display's scale.
pub fn factor_source<D>(d: &D, factor: f64) -> crate::scale::FactorSource
where
    D: winit::raw_window_handle::HasDisplayHandle + ?Sized,
{
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(source) = x11::factor_source(d, factor) {
        return source;
    }
    let _ = (d, factor);
    crate::scale::FactorSource::Display
}

/// What the desktop prefers, asked in a thread of its own: the programs asked may take seconds.
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) mod dark {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    #[derive(Clone, Copy)]
    struct State {
        /// The last answer; None before the first one.
        known: Option<bool>,
        asking: bool,
    }

    static STATE: Mutex<State> = Mutex::new(State { known: None, asking: false });
    static ANSWERED: Condvar = Condvar::new();
    /// How long the first window waits for the answer, so that it does not open light and turn
    /// dark.
    const FIRST: Duration = Duration::from_millis(500);

    /// Whether to draw dark, as far as known, light until then; `changed` is called from another
    /// thread when it turns out otherwise ([`known`]).
    pub fn ask(changed: impl FnOnce() + Send + 'static) -> bool {
        let Ok(mut state) = STATE.lock() else { return false };
        let shown = state.known;
        if !std::mem::replace(&mut state.asking, true) {
            std::thread::spawn(move || {
                let answer = super::prefers_dark().unwrap_or(false);
                let Ok(mut state) = STATE.lock() else { return };
                let before = state.known.replace(answer);
                state.asking = false;
                drop(state);
                ANSWERED.notify_all();
                if before != Some(answer) {
                    changed();
                }
            });
        }
        if let Some(dark) = shown {
            return dark;
        }
        let waited = ANSWERED.wait_timeout_while(state, FIRST, |s| s.known.is_none());
        waited.is_ok_and(|(s, _)| s.known == Some(true))
    }

    /// The last answer.
    pub fn known() -> Option<bool> {
        STATE.lock().ok()?.known
    }
}

/// Whether the desktop prefers dark colours, where winit cannot tell (Linux): the desktop
/// portal's `org.freedesktop.appearance color-scheme` (GNOME, KDE and others), else GNOME's
/// `color-scheme` setting. None if neither answers or there is no preference.
#[cfg(all(unix, not(target_os = "macos")))]
fn prefers_dark() -> Option<bool> {
    use std::process::{Command, Stdio};
    let run = |program: &str, args: &[&str]| -> Option<String> {
        let out =
            Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output();
        out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into())
    };
    let portal = run(
        "gdbus",
        &[
            "call",
            "--session",
            "--timeout",
            "1",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
    );
    if let Some(scheme) = portal.as_deref().and_then(portal_scheme) {
        return scheme;
    }
    let gnome = run("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"])?;
    gnome_scheme(&gnome)
}

/// The portal's answer `(<<uint32 1>>,)`: 1 dark, 2 light, 0 no preference (then None).
/// The outer None: no number in it.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn portal_scheme(answer: &str) -> Option<Option<bool>> {
    let n = answer.split("uint32").nth(1)?.trim_start().chars().next()?.to_digit(10)?;
    Some(match n {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    })
}

/// GNOME's `color-scheme`: 'prefer-dark', 'prefer-light' or 'default'.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn gnome_scheme(value: &str) -> Option<bool> {
    let v = value.trim().trim_matches('\'');
    match v {
        "prefer-dark" => Some(true),
        "prefer-light" => Some(false),
        _ => None,
    }
}

// Makes a dialog belong to its owner where winit cannot: on X11 transient for it. Nothing
// elsewhere (macOS and Wayland give it its owner as the parent when it is created).
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) use x11::monitor_size;
#[cfg(all(unix, not(target_os = "macos")))]
pub use x11::transient_for as set_owner;

#[cfg(not(any(all(unix, not(target_os = "macos")), target_family = "wasm")))]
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

#[cfg(test)]
mod scheme_tests {
    use super::{gnome_scheme, portal_scheme};

    #[test]
    fn the_desktops_colour_scheme_is_read() {
        assert_eq!(portal_scheme("(<<uint32 1>>,)\n"), Some(Some(true)));
        assert_eq!(portal_scheme("(<uint32 2>,)\n"), Some(Some(false)));
        assert_eq!(portal_scheme("(<<uint32 0>>,)"), Some(None));
        assert_eq!(portal_scheme("Error: no such method"), None);
        assert_eq!(gnome_scheme("'prefer-dark'\n"), Some(true));
        assert_eq!(gnome_scheme("'default'\n"), None);
    }
}
