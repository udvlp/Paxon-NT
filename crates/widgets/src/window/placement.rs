//! Where a form's window goes (its `Placement`, kept on a monitor), its caption buttons and
//! its outer rectangle.

use crate::scale::Scale;
use crate::widget::{self, Border, Placement};
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowButtons};

/// A rectangle on the desktop: of a window or a monitor, in the physical pixels in which the
/// system places windows. No [`Rect`](crate::Rect), which is in the logical pixels of a form or
/// in those of its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScreenRect {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
}

impl ScreenRect {
    pub(super) const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        ScreenRect { x, y, w, h }
    }

    fn right(self) -> i32 {
        self.x + self.w
    }

    fn bottom(self) -> i32 {
        self.y + self.h
    }

    fn contains(self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
}

/// Where a form's window goes, in physical pixels: `outer` is its size with frame, `scale` the
/// factor from logical pixels; `owner`, `main` and `screen` are the outer rectangles of the
/// owner, the main form and the monitor the window goes to. `None`: the system decides.
pub(super) fn place(
    position: Placement,
    outer: (i32, i32),
    scale: Scale,
    owner: Option<ScreenRect>,
    main: Option<ScreenRect>,
    screen: Option<ScreenRect>,
) -> Option<(i32, i32)> {
    let centre = |r: ScreenRect| (r.x + (r.w - outer.0) / 2, r.y + (r.h - outer.1) / 2);
    let on_screen = || screen.map(centre);
    // centred over a form: not beyond the screen's top left corner
    let clamp = |(x, y): (i32, i32)| match screen {
        Some(s) => (x.max(s.x), y.max(s.y)),
        None => (x, y),
    };
    match position {
        Placement::CenterOnScreen | Placement::CenterOnDesktop => on_screen(),
        Placement::CenterOnMain => main.map(centre).map(clamp).or_else(on_screen),
        Placement::CenterOnOwner => owner.or(main).map(centre).map(clamp).or_else(on_screen),
        Placement::Default | Placement::DefaultPosition => None,
        Placement::Saved { x, y, .. } => Some((scale.px(x), scale.px(y))),
        // sized and placed by the host (`share_of`)
        Placement::WorkArea { .. } => None,
    }
}

/// The scale to restore a stored position (`Placement::Saved`, logical pixels) with. It was
/// divided by the scale of the monitor the window was on, which need not be `scale`, that of
/// the new window (made on the monitor of its owner or the primary one): with `scale` the
/// window would land on another monitor or beside its place. A position stored with its scale
/// (`stored`) goes back with that one, which gives the physical position exactly, whatever the
/// monitors' scales are now. Without it (stored by an older version) the scale is inferred:
/// `monitors` is every monitor's rectangle in physical pixels and its scale. The position
/// stays as `scale` gives it if that is on a monitor of this scale; else it goes to the first
/// monitor that holds the position at its own scale; `scale` if there is none.
pub(super) fn saved_scale(
    x: i32,
    y: i32,
    stored: Option<Scale>,
    scale: Scale,
    monitors: &[(ScreenRect, Scale)],
) -> Scale {
    if let Some(s) = stored {
        return s;
    }
    let holds = |&&(m, s): &&(ScreenRect, Scale)| m.contains(s.px(x), s.px(y));
    let mut fitting = monitors.iter().filter(holds).map(|&(_, s)| s).peekable();
    let first = fitting.peek().copied();
    if fitting.any(|s| s == scale) { scale } else { first.unwrap_or(scale) }
}

/// The outer rectangle of a window `num`/`den` as wide and high as `area`, centred on it
/// (`TMainWindow.FormCreate` without stored bounds).
pub(super) fn share_of(area: ScreenRect, num: i32, den: i32) -> ScreenRect {
    let den = den.max(1);
    let (w, h) = (area.w * num / den, area.h * num / den);
    let x = area.x / 2 + area.right() / 2 - w / 2;
    let y = area.y / 2 + area.bottom() / 2 - h / 2;
    ScreenRect::new(x, y, w, h)
}

/// The work area in physical pixels: on Windows the primary monitor's without the taskbar
/// (`Screen.WorkAreaRect`), elsewhere `screen`, the monitor's rectangle.
///
/// `GetMonitorInfoW` rather than `SPI_GETWORKAREA`: the latter gives the work area scaled to
/// 96 dpi even in a per-monitor DPI-aware program (at 200 % half the size).
pub(super) fn work_area(screen: Option<ScreenRect>) -> Option<ScreenRect> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MonitorFromPoint(pt: Point, flags: u32) -> *mut std::ffi::c_void;
        }
        const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
        // SAFETY: MonitorFromPoint takes the point by value and returns a monitor handle
        let monitor = unsafe { MonitorFromPoint(Point { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if let Some((_, work)) = win_monitor::info(monitor) {
            return Some(work);
        }
    }
    screen
}

/// An outer size measured at the scale `at`, in the pixels of a monitor of the scale `there`,
/// which the window takes on when it is moved to it.
pub(super) fn size_there(outer: (i32, i32), at: Scale, there: Scale) -> (i32, i32) {
    let k = |v: i32| {
        let (v, d) = (i64::from(v) * i64::from(there.dpi()), i64::from(at.dpi()));
        ((v + d / 2) / d) as i32
    };
    (k(outer.0), k(outer.1))
}

/// The scale of the monitor that (`x`, `y`) lies on, each monitor's rectangle in its own pixels.
pub(super) fn scale_at(x: i32, y: i32, monitors: &[(ScreenRect, Scale)]) -> Option<Scale> {
    monitors.iter().find(|(m, _)| m.contains(x, y)).map(|&(_, s)| s)
}

/// The corner (`x`, `y`) in the pixels of a monitor of the scale `there`, for winit. macOS has
/// its places in points, and winit turns pixels into them with the scale of the monitor the
/// window is on now, which need not be that monitor's: it gets the points.
pub(super) fn position_there(x: i32, y: i32, there: Scale) -> winit::dpi::Position {
    if cfg!(target_os = "macos") {
        let k = f64::from(there.dpi()) / 96.0;
        winit::dpi::LogicalPosition::new(f64::from(x) / k, f64::from(y) / k).into()
    } else {
        winit::dpi::PhysicalPosition::new(x, y).into()
    }
}

/// A monitor's rectangle in physical pixels, as winit 0.30's `position` and `size` gave it.
pub(super) fn monitor_rect(
    el: &dyn winit::event_loop::ActiveEventLoop,
    m: &MonitorHandle,
) -> Option<ScreenRect> {
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let _ = el;
    #[cfg(windows)]
    {
        // `rcMonitor` (winit 0.31 gives only the size of the display mode)
        win_monitor::info(m.native_id() as usize as *mut std::ffi::c_void).map(|(r, _)| r)
    }
    #[cfg(target_os = "macos")]
    {
        // the display's size in points at its scale (winit 0.31 gives the display mode's
        // pixels)
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGDisplayPixelsWide(display: u32) -> usize;
            fn CGDisplayPixelsHigh(display: u32) -> usize;
        }
        let p = m.position()?;
        let display = m.native_id() as u32;
        // SAFETY: plain queries of a display id; an unknown one gives 0
        let (w, h) = unsafe { (CGDisplayPixelsWide(display), CGDisplayPixelsHigh(display)) };
        let k = m.scale_factor();
        Some(ScreenRect::new(
            p.x,
            p.y,
            (w as f64 * k).round() as i32,
            (h as f64 * k).round() as i32,
        ))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        // the current mode, 0 × 0 without one
        let p = m.position()?;
        // X11: what the monitor shows of the screen; its mode has width and height the other
        // way round when the picture is turned
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Some((w, h)) = crate::desktop::monitor_size(el, m.native_id()) {
            return Some(ScreenRect::new(p.x, p.y, w, h));
        }
        let s = m.current_video_mode().map_or(winit::dpi::PhysicalSize::new(0, 0), |v| v.size());
        Some(ScreenRect::new(p.x, p.y, s.width as i32, s.height as i32))
    }
}

/// `GetMonitorInfoW`.
#[cfg(windows)]
mod win_monitor {
    use super::ScreenRect;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        size: u32,
        monitor: WinRect,
        work: WinRect,
        flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetMonitorInfoW(monitor: *mut std::ffi::c_void, info: *mut MonitorInfo) -> i32;
    }

    /// The monitor's rectangle and its work area (physical pixels); None if the system does
    /// not give them or the work area is empty.
    pub(super) fn info(monitor: *mut std::ffi::c_void) -> Option<(ScreenRect, ScreenRect)> {
        let mut info =
            MonitorInfo { size: size_of::<MonitorInfo>() as u32, ..MonitorInfo::default() };
        // SAFETY: `info` is a MONITORINFO with its size set; the handle came from the system
        let ok = !monitor.is_null() && unsafe { GetMonitorInfoW(monitor, &raw mut info) } != 0;
        let rect = |r: WinRect| ScreenRect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
        let (m, w) = (info.monitor, info.work);
        (ok && w.right > w.left && w.bottom > w.top).then(|| (rect(m), rect(w)))
    }
}

/// The top left corner for the outer rectangle `r` on the monitor nearest to it: no larger
/// than that monitor, moved inside it. Without monitors `r` stays.
///
/// The frame may stick out by `frame` pixels left, right and below: Windows 10 and 11 count an
/// invisible resize border of that width to the window (7 px at 100 %), so a window at the
/// monitor's left edge, or snapped to a half, begins left of it. Pushed in, it would come back
/// that far beside its place.
pub(super) fn onto_monitor(r: ScreenRect, monitors: &[ScreenRect], frame: i32) -> (i32, i32) {
    let distance = |m: &ScreenRect| {
        let dx = (m.x - r.x).max(r.x - m.right()).max(0) as i64;
        let dy = (m.y - r.y).max(r.y - m.bottom()).max(0) as i64;
        dx * dx + dy * dy
    };
    let Some(&m) = monitors.iter().min_by_key(|m| distance(m)) else { return (r.x, r.y) };
    let f = frame.max(0);
    let m = ScreenRect::new(m.x - f, m.y, m.w + 2 * f, m.h + f);
    let (w, h) = (r.w.min(m.w), r.h.min(m.h));
    let x = r.x.max(m.x).min(m.right() - w);
    let y = r.y.max(m.y).min(m.bottom() - h);
    (x, y)
}

/// The frame's buttons; dialogs and tool windows have at most Close (none without a system
/// menu). On Windows a window without a system menu has none to show (`sysmenu`); its Close
/// stays enabled there, as Alt+F4 closes it in Delphi.
pub(super) fn window_buttons(b: &widget::CaptionButtons, border: Border) -> WindowButtons {
    if !b.system_menu {
        return if cfg!(windows) { WindowButtons::CLOSE } else { WindowButtons::empty() };
    }
    if matches!(border, Border::Dialog | Border::ToolWindow | Border::ResizableToolWindow) {
        return WindowButtons::CLOSE;
    }
    let mut buttons = WindowButtons::CLOSE;
    if b.minimize {
        buttons |= WindowButtons::MINIMIZE;
    }
    if b.maximize {
        buttons |= WindowButtons::MAXIMIZE;
    }
    buttons
}

pub(super) fn outer_rect(w: &dyn Window) -> Option<ScreenRect> {
    let p = w.outer_position().ok()?;
    let s = w.outer_size();
    Some(ScreenRect::new(p.x, p.y, s.width as i32, s.height as i32))
}

/// The window's outer rectangle and whether its position is known: without one (Wayland) the
/// size, at the corner known before (`old`, `placed`).
pub(super) fn normal_rect(
    w: &dyn Window,
    old: Option<ScreenRect>,
    placed: bool,
) -> (Option<ScreenRect>, bool) {
    if let Some(r) = outer_rect(w) {
        return (Some(r), true);
    }
    let s = w.outer_size();
    let (x, y) = old.map_or((0, 0), |r| (r.x, r.y));
    (Some(ScreenRect::new(x, y, s.width as i32, s.height as i32)), placed)
}

#[cfg(windows)]
pub(super) fn hwnd(w: &dyn Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}
