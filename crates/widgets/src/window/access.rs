//! The windows and assistive programs: hands the tree of a form (`crate::access`) to the
//! system's interface for them (UI Automation on Windows, NSAccessibility on macOS, AT-SPI on
//! Linux and the BSDs) and takes what they do back to the event loop.
//!
//! No tree is made until such a program asks for one.

use std::sync::{Arc, Mutex, PoisonError};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use super::FormId;
use super::forms::Slot;
use crate::access::{Place, Told, tree};
use crate::font::Fonts;

/// What assistive programs have asked of the windows, for the event loop: it is asked from
/// within calls of the system, on Linux from another thread.
#[derive(Clone, Default)]
pub(super) struct Asks(Arc<Mutex<Vec<(FormId, Ask)>>>);

pub(super) enum Ask {
    /// One looks at the window for the first time.
    Tree,
    Act(ActionRequest),
}

impl Asks {
    /// What has been asked since the last call.
    pub(super) fn take(&self) -> Vec<(FormId, Ask)> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Passes on what is asked of the window of `form`.
#[derive(Clone)]
struct Handler {
    form: FormId,
    asks: Asks,
    proxy: EventLoopProxy,
}

impl Handler {
    fn ask(&self, ask: Ask) {
        self.asks.0.lock().unwrap_or_else(PoisonError::into_inner).push((self.form, ask));
        self.proxy.wake_up();
    }
}

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // the form may be in use further up in the call: it comes with the next frame
        self.ask(Ask::Tree);
        None
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        self.ask(Ask::Act(request));
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl accesskit::DeactivationHandler for Handler {
    fn deactivate_accessibility(&mut self) {}
}

/// The connection of one window. On Windows it goes before the window does.
pub(super) struct Bridge {
    #[cfg(windows)]
    adapter: accesskit_windows::SubclassingAdapter,
    #[cfg(target_os = "macos")]
    adapter: accesskit_macos::SubclassingAdapter,
    #[cfg(all(unix, not(target_os = "macos")))]
    adapter: accesskit_unix::Adapter,
    told: Told,
}

impl Bridge {
    /// Connects `window`, which has not been shown yet; `None` if it is none of the system's.
    pub(super) fn new(
        window: &dyn Window,
        form: FormId,
        asks: &Asks,
        proxy: &EventLoopProxy,
    ) -> Option<Bridge> {
        let handler = Handler { form, asks: asks.clone(), proxy: proxy.clone() };
        #[cfg(windows)]
        let adapter = {
            let hwnd = accesskit_windows::HWND(super::placement::hwnd(window)? as *mut _);
            accesskit_windows::SubclassingAdapter::new(hwnd, handler.clone(), handler)
        };
        #[cfg(target_os = "macos")]
        let adapter = {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let RawWindowHandle::AppKit(h) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            // SAFETY: the view of a window that lives, on the thread of its event loop
            unsafe {
                let view = h.ns_view.as_ptr();
                accesskit_macos::SubclassingAdapter::new(view, handler.clone(), handler)
            }
        };
        #[cfg(all(unix, not(target_os = "macos")))]
        let adapter = {
            let _ = window;
            accesskit_unix::Adapter::new(handler.clone(), handler.clone(), handler)
        };
        Some(Bridge { adapter, told: Told::default() })
    }

    /// The form as it is drawn now, if an assistive program is there.
    pub(super) fn update(&mut self, fonts: &Fonts, s: &Slot, place: &Place) {
        let told = &mut self.told;
        let form = || tree(&s.root, &s.interaction, fonts, place, told).update;
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(events) = self.adapter.update_if_active(form) {
            events.raise();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        self.adapter.update_if_active(form);
    }

    /// The window got or lost the focus (Windows tells the adapter itself).
    pub(super) fn focused(&mut self, on: bool) {
        #[cfg(windows)]
        let _ = on;
        #[cfg(target_os = "macos")]
        if let Some(events) = self.adapter.update_view_focus_state(on) {
            events.raise();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        self.adapter.update_window_focus_state(on);
    }

    /// The window has moved or has another size (the others ask the window itself; Wayland does
    /// not say where a window is).
    #[cfg(all(unix, not(target_os = "macos")))]
    pub(super) fn moved(&mut self, window: &dyn Window) {
        use accesskit::Rect;
        let at = window.outer_position().unwrap_or_default();
        let (outer, inner) = (window.outer_size(), window.surface_size());
        let inset = window.surface_position();
        let rect = |x: i32, y: i32, w: u32, h: u32| {
            let (x, y) = (f64::from(x), f64::from(y));
            Rect::new(x, y, x + f64::from(w), y + f64::from(h))
        };
        self.adapter.set_root_window_bounds(
            rect(at.x, at.y, outer.width, outer.height),
            rect(at.x + inset.x, at.y + inset.y, inner.width, inner.height),
        );
    }
}
