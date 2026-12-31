//! The window host: the window of each open form (`FormWindow`), opening windows, calling the
//! program, carrying out closes and modality, painting, resizing and keys.

use crate::bitmap::Rect;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Event, Key, Mods};
use crate::interact::Interaction;
use crate::widget::{Border, DialogResult, Placement, WindowState};
use portable::time::Instant;
use std::collections::HashMap;
use std::rc::Rc;
use winit::cursor::CursorIcon;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ButtonSource, ElementState, KeyEvent, PointerKind, PointerSource, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::{UserAttentionType, Window, WindowAttributes, WindowId};

use super::forms::{Context, Forms};
use super::input::{
    cursor_icon, left_of_one, mods_of, named_key, printable, shortcut_char, text_allowed,
    text_cursor_at,
};
use super::paint::{form_border, new_surface, paint_form};
#[cfg(windows)]
use super::placement::hwnd;
use super::placement::{
    ScreenRect, monitor_rect, normal_rect, onto_monitor, outer_rect, place, position_there,
    saved_scale, scale_at, share_of, size_there, window_buttons, work_area,
};
use super::{
    AppEvent, Appearance, CARET_BLINK, Error, Flash, Flow, FormId, Surface, WHEEL_LINES, closes,
    display_scale, used_up,
};
use crate::scale::Scale;
use winit::window::Theme;

/// The window of one form.
pub(super) struct FormWindow {
    /// Files and text dragged from other programs (revoked first, while the window exists).
    #[cfg(windows)]
    _drop_target: Option<crate::ole_drop::Registration>,
    /// Screen readers and the like (disconnected before the window goes).
    #[cfg(not(target_family = "wasm"))]
    pub(super) access: Option<super::access::Bridge>,
    pub(super) window: Rc<dyn Window>,
    pub(super) surface: Surface,
    /// The form's image, drawn anew into the same memory for every frame.
    pub(super) frame: crate::bitmap::Bitmap,
    /// The scale the form is drawn at: its display's.
    pub(super) scale: Scale,
    /// The form's `border_width` (logical pixels) between the window's edge and the controls.
    pub(super) border: i32,
    pub(super) mods: Mods,
    /// The mouse position in logical pixels, if it is over the window.
    pub(super) mouse: Option<(i32, i32)>,
    /// Where the mouse was last over the window: a button released outside still ends the
    /// capture there.
    pub(super) last_mouse: (i32, i32),
    /// Files dropped and where (logical pixels), passed on once the drop is complete.
    pub(super) dropped: Vec<std::path::PathBuf>,
    pub(super) drop_at: Option<(i32, i32)>,
    /// The drop whose files have been asked for and not all come yet.
    #[cfg(not(windows))]
    pub(super) fetching: Option<winit::data_transfer::DataTransferId>,
    /// Files from another program are dragged over the window (winit's drag and drop; on
    /// Windows the drop target reports drags itself).
    #[cfg(not(windows))]
    pub(super) dragging: bool,
    /// Where winit last saw the drag (physical pixels of the client area), if it says.
    #[cfg(not(windows))]
    pub(super) drag_at: Option<PhysicalPosition<f64>>,
    /// The drag has left the window without a drop; the program is told at the next pass.
    #[cfg(not(windows))]
    pub(super) drag_left: bool,
    /// Wheel movement not yet passed on, in lines.
    pub(super) wheel: f64,
    /// Wheel movement with Ctrl not yet passed on as `AppEvent::ZoomWheel`, in notches.
    pub(super) zoom: f64,
    pub(super) cursor: CursorIcon,
    pub(super) focused: bool,
    /// Whether the caret is shown in this blink phase (to be passed to painting).
    pub(super) caret_visible: bool,
    /// A new frame is asked for, and that for nothing but the caret (`blink`).
    pub(super) redraw: bool,
    pub(super) blink: bool,
    pub(super) next_blink: Instant,
    /// Alt is down and nothing else was pressed since: releasing it enters menu mode.
    pub(super) alt_alone: bool,
    /// A modal dialog takes the input away (on Windows the window is disabled as well).
    pub(super) blocked: bool,
    /// The caret rectangle last given to the IME (logical pixels).
    pub(super) ime_area: Option<Rect>,
    /// The window stays above the others: the form's `stay_on_top`, or (not on Windows) its
    /// owner's.
    on_top: bool,
    /// The outer rectangle while neither maximized nor minimized (physical pixels), as
    /// `GetWindowPlacement` gives `rcNormalPosition`.
    normal: Option<ScreenRect>,
    /// Whether `normal` has the window's real position: Wayland tells a window only its size.
    placed: bool,
    /// The outer size asked for while the frame was not known yet (X11).
    settle: Option<PhysicalSize<u32>>,
    /// Wayland: the window of a fixed size, made resizable, is still to be fixed (`fix_size`).
    fix: bool,
    /// The title the window has: the form's caption, set again when that changes (another
    /// language).
    pub(super) title: String,
}

/// Whether the window is maximized (zoomed). macOS: only a resizable window can be; winit asks
/// a window without a frame or not resizable by switching its style mask for a moment, which
/// moves and resizes it, so asking at each move or resize never ended (the splash screen).
pub(super) fn is_maximized(w: &dyn Window) -> bool {
    if cfg!(target_os = "macos") && !w.is_resizable() {
        return false;
    }
    w.is_maximized()
}

/// Wayland: whether a window of a fixed size is made resizable and fixed once its frame is
/// known (`FormWindow::fix_size`). winit fixes it at once, before it has made its frame: it gives
/// the compositor the size without the frame as the largest and smallest size with it, and GNOME
/// made the window smaller by its title bar (the colour dialog lost OK and Cancel).
fn fix_later(el: &dyn ActiveEventLoop, border: Border) -> bool {
    let fixed = !matches!(border, Border::Resizable | Border::ResizableToolWindow | Border::None);
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        fixed && el.is_wayland()
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        let _ = (el, fixed);
        false
    }
}

impl FormWindow {
    /// Wayland: fixes a window of a fixed size at its size, once the compositor has configured
    /// it, which also gives it its frame (`fix_later`).
    pub(super) fn fix_size(&mut self) {
        if std::mem::take(&mut self.fix) {
            self.window.set_resizable(false);
        }
    }

    /// X11: the window manager frames a window only once it is shown. The outer size asked for
    /// before (a stored one, a share of the work area) was taken as the inner size; once the
    /// frame is known (before that, there is no frame to size the window with), the inner size
    /// becomes that much smaller. Else the window would grow by its frame at every start.
    pub(super) fn settle_frame(&mut self) {
        let Some(wanted) = self.settle else { return };
        let (outer, inner) = (self.window.outer_size(), self.window.surface_size());
        if outer != inner {
            self.settle = None;
            let fw = outer.width.saturating_sub(inner.width);
            let fh = outer.height.saturating_sub(inner.height);
            let size = PhysicalSize::new(
                wanted.width.saturating_sub(fw).max(1),
                wanted.height.saturating_sub(fh).max(1),
            );
            if size != inner {
                let _ = self.window.request_surface_size(size.into());
            }
        }
    }

    /// Remembers the outer rectangle if the window is in its normal state.
    pub(super) fn track_normal(&mut self) {
        if !is_maximized(&*self.window) && self.window.is_minimized() != Some(true) {
            (self.normal, self.placed) = normal_rect(&*self.window, self.normal, self.placed);
        }
    }

    /// Writes where the window was into the form, for the program to store: position and outer
    /// size of the normal (restored) window in logical pixels, frame included, and the state.
    pub(super) fn store_placement(&self, root: &mut Control) {
        // (in a page there is no place to come back to)
        if cfg!(target_family = "wasm") {
            return;
        }
        let Some(w) = root.window_mut() else { return };
        w.state = if self.window.is_minimized() == Some(true) {
            WindowState::Minimized
        } else if is_maximized(&*self.window) {
            WindowState::Maximized
        } else {
            WindowState::Normal
        };
        if let Some(r) = self.normal {
            let k = self.scale;
            // with the scale: the corner goes back to its physical place on any monitor
            if self.placed {
                w.placement =
                    Placement::Saved { x: k.logical(r.x), y: k.logical(r.y), scale: Some(k) };
            }
            w.outer_size = Some((k.logical(r.w), k.logical(r.h)));
        }
    }

    /// Where the mouse is now, in logical pixels of the client area (during a drag the window
    /// gets no mouse moves): asked of the system, else where winit last saw the drag.
    #[cfg(not(windows))]
    pub(super) fn cursor_now(&self) -> Option<(i32, i32)> {
        let at = crate::desktop::pointer_in(&*self.window).or(self.drag_at);
        at.map(|p| self.logical(p)).or(self.mouse)
    }

    /// A position in the window's client area in logical pixels of the form: the logical
    /// pixel whose physical pixels (as painting rounds them) hold it.
    pub(super) fn logical(&self, p: PhysicalPosition<f64>) -> (i32, i32) {
        let (s, inset) = (self.scale, self.scale.px(self.border));
        let at = |v: f64| s.logical(v.floor() as i32 - inset);
        (at(p.x), at(p.y))
    }

    /// The window got or lost the focus.
    pub(super) fn set_focused(&mut self, on: bool) {
        self.focused = on;
        #[cfg(not(target_family = "wasm"))]
        if let Some(a) = &mut self.access {
            a.focused(on);
        }
    }

    /// How the form `s` is in this window, its own.
    #[cfg(not(target_family = "wasm"))]
    pub(super) fn place(&self, s: &super::forms::Slot) -> crate::access::Place {
        crate::access::Place {
            scale: self.scale,
            inset: self.scale.px(self.border),
            dialog: s.owner.is_some(),
            modal: s.modal,
            focused: self.focused,
        }
    }

    /// The window has moved or has another size.
    pub(super) fn moved(&mut self) {
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Some(a) = &mut self.access {
            a.moved(&*self.window);
        }
    }

    /// Asks for the window to be drawn anew.
    pub(super) fn redraw(&mut self) {
        self.blink = false;
        self.redraw = true;
        self.window.request_redraw();
    }

    /// The caret comes or goes: asks for it to be drawn, if nothing else is.
    pub(super) fn blink(&mut self) {
        self.caret_visible = !self.caret_visible;
        self.blink = !self.redraw;
        self.window.request_redraw();
    }

    /// The caret is shown again and blinks from now (as `SetCaretPos` does after input).
    pub(super) fn restart_caret(&mut self) {
        self.caret_visible = true;
        self.next_blink = Instant::now() + CARET_BLINK;
    }

    pub(super) fn update_cursor(&mut self, root: &Control, ia: &Interaction, fonts: &Fonts) {
        let icon = match self.mouse {
            Some((x, y)) => match ia.cursor_at(root, fonts, x, y).map(cursor_icon) {
                Some(icon) => icon,
                None if text_cursor_at(root, fonts, x, y) => CursorIcon::Text,
                None => CursorIcon::Default,
            },
            None => CursorIcon::Default,
        };
        if icon != self.cursor {
            self.cursor = icon;
            self.window.set_cursor(icon.into());
        }
    }
}

/// How far the start of the program is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Startup {
    /// `AppEvent::Preparing` is to come (again) before the main window gets its own.
    Preparing,
    /// `Preparing` has been sent; the main window is to come.
    Prepared,
    /// The main window has its window.
    Running,
}

pub(super) struct Host<'f, H> {
    pub(super) fonts: &'f Fonts,
    pub(super) startup: Startup,
    pub(super) handler: H,
    pub(super) forms: Forms,
    pub(super) windows: HashMap<FormId, FormWindow>,
    pub(super) ids: HashMap<WindowId, FormId>,
    pub(super) main: FormId,
    /// The main form's `DialogResult` and controls once it has closed.
    pub(super) result: Option<(DialogResult, Control)>,
    pub(super) error: Option<Error>,
    /// A window lost the focus since the last `about_to_wait`, which hides the hints if no
    /// window of the program has it then.
    pub(super) focus_lost: bool,
    /// The program is the active one, as far as the events tell (`still_active`); true at the
    /// start, as the user has just started it.
    pub(super) active: bool,
    /// Set by the program's wakers.
    pub(super) woken: super::Woken,
    /// The appearance the program chose (`Context::set_appearance`); None: never chosen, the
    /// colours stay as `color::set_dark` left them and the frames follow the system.
    pub(super) appearance: Option<Appearance>,
    /// Wakes the event loop from other threads.
    #[cfg(not(target_family = "wasm"))]
    pub(super) proxy: winit::event_loop::EventLoopProxy,
    /// What screen readers and the like have asked for.
    #[cfg(not(target_family = "wasm"))]
    pub(super) asks: super::access::Asks,
}

impl<H: FnMut(&mut Context, AppEvent) -> Flow> Host<'_, H> {
    /// Whether the program is the active one; a window that has the focus may not have heard of
    /// it yet.
    fn is_active(&self) -> bool {
        self.active || self.windows.values().any(|f| f.focused || f.window.has_focus())
    }

    /// Creates the window of form `id`, placed as its `placement` says, owned by the owner's
    /// window. A dialog takes the focus only if the program is the `active` one.
    fn open_window(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        active: bool,
    ) -> Result<(), Error> {
        let slot = self.forms.get(id).expect("open form");
        let root = &slot.root;
        let fw = root.window().cloned().unwrap_or_default();
        let border = form_border(root);
        let (w, h) =
            ((root.rect.w.max(1) + 2 * border) as u32, (root.rect.h.max(1) + 2 * border) as u32);
        let owner = slot.owner.and_then(|o| self.windows.get(&o));
        // the monitor of the owner, else of the main window, else the primary one; Wayland
        // names no primary monitor (and no current one), so then the first
        let monitor = owner
            .or_else(|| self.windows.get(&self.main))
            .and_then(|o| o.window.current_monitor())
            .or_else(|| el.primary_monitor())
            .or_else(|| el.available_monitors().next());
        let guess = display_scale(el, monitor.as_ref().map_or(1.0, |m| m.scale_factor()));
        // Windows: in the guessed monitor's pixels. Elsewhere in logical pixels: a Wayland
        // window has scale 1 until it is shown on a monitor, and a size in the monitor's pixels
        // would first make it that factor larger.
        let size: winit::dpi::Size = if cfg!(windows) {
            PhysicalSize::<u32>::from(guess.size(w, h)).into()
        } else {
            winit::dpi::LogicalSize::new(w, h).into()
        };
        let title = fw.caption.clone();
        // Windows keeps an owned window above its owner, also above one that stays on top.
        // Elsewhere the window level decides: a dialog of a window that stays on top would
        // open behind it, out of sight, while its owner is blocked.
        let on_top = fw.stay_on_top || (!cfg!(windows) && owner.is_some_and(|o| o.on_top));
        let attrs = self.window_attributes(el, id, size, guess, on_top).with_active(active);
        // Windows: owned by the owner's window (`sysmenu`)
        #[cfg(windows)]
        let owner_hwnd = owner.and_then(|o| hwnd(&*o.window));
        // in a page: a canvas of ours, whose keys come from the field beside it
        #[cfg(target_family = "wasm")]
        let attrs = {
            let owner = slot.owner.filter(|_| id != self.main);
            let canvas = super::web::open(id, &fw, id == self.main, owner);
            attrs.with_platform_attributes(Box::new(
                winit::platform::web::WindowAttributesWeb::default()
                    .with_canvas(Some(canvas))
                    .with_focusable(false),
            ))
        };
        let window: Rc<dyn Window> = Rc::from(el.create_window(attrs)?);
        // the frame not known before the window is shown (X11): see `settle_frame`
        let unframed = window.outer_size() == window.surface_size();
        // its owner; no title bar buttons at all without biSystemMenu; no icon on a dialog. The
        // client area keeps its size when the frame changes.
        #[cfg(windows)]
        if let Some(h) = hwnd(&*window) {
            let inner = window.surface_size();
            super::sysmenu::apply(
                h,
                owner_hwnd,
                !fw.buttons.system_menu,
                fw.border == Border::Dialog,
            );
            if window.surface_size() != inner {
                let _ = window.request_surface_size(inner.into());
            }
            // the program's icon; dialogs have none, as in Delphi
            if fw.border != Border::Dialog {
                super::sysmenu::set_icon(h);
            }
        }
        // before it is shown, so that the window manager sees it at once
        #[cfg(not(any(windows, target_family = "wasm")))]
        if let Some(o) = owner {
            crate::desktop::set_owner(&*window, &*o.window);
        }
        let scale = display_scale(&*window, window.scale_factor());
        let wanted = PhysicalSize::from(scale.size(w, h));
        let mut wanted_outer = size_window(&*window, &fw, scale, wanted);
        if cfg!(target_family = "wasm") {
            #[cfg(target_family = "wasm")]
            super::web::place(id, fw.placement == Placement::CenterOnOwner);
        } else if let Some(size) =
            self.place_window(el, id, &*window, monitor.as_ref(), scale, guess)
        {
            wanted_outer = Some(size);
        }
        let dialog = slot.owner.is_some();
        let state = fw.state;
        let settle = wanted_outer.filter(|_| {
            !cfg!(windows) && unframed && fw.border != Border::None && state == WindowState::Normal
        });
        enable_ime(&*window);
        #[cfg(not(target_family = "wasm"))]
        let access = super::access::Bridge::new(&*window, id, &self.asks, &self.proxy);
        window.set_visible(true);
        let (normal, placed) = normal_rect(&*window, None, false);
        match state {
            WindowState::Maximized => window.set_maximized(true),
            WindowState::Minimized => window.set_minimized(true),
            WindowState::Normal => {}
        }
        // (the main window of a page too: nothing else in it takes the keys)
        if (dialog || cfg!(target_family = "wasm")) && active {
            to_front(&*window, id);
        }
        let surface = new_surface(&window)?;
        // a window opened behind another one has no focus: no blinking caret, and the program
        // counts as deactivated once its focused window loses the focus
        let focused = window.has_focus();
        self.ids.insert(window.id(), id);
        self.windows.insert(
            id,
            FormWindow {
                #[cfg(windows)]
                _drop_target: hwnd(&*window).and_then(crate::ole_drop::register),
                #[cfg(not(target_family = "wasm"))]
                access,
                window,
                surface,
                frame: crate::bitmap::Bitmap::new(0, 0, crate::color::Rgb(0)),
                scale,
                border,
                mods: Mods::default(),
                mouse: None,
                last_mouse: (0, 0),
                dropped: Vec::new(),
                drop_at: None,
                #[cfg(not(windows))]
                fetching: None,
                #[cfg(not(windows))]
                dragging: false,
                #[cfg(not(windows))]
                drag_at: None,
                #[cfg(not(windows))]
                drag_left: false,
                wheel: 0.0,
                zoom: 0.0,
                cursor: CursorIcon::Default,
                focused,
                caret_visible: true,
                redraw: true,
                blink: false,
                next_blink: Instant::now() + CARET_BLINK,
                alt_alone: false,
                blocked: false,
                ime_area: None,
                on_top,
                normal,
                placed,
                settle,
                fix: fix_later(el, fw.border),
                title,
            },
        );
        Ok(())
    }

    /// The attributes of the new window of form `id`: of `size`, its frame, its owner and the
    /// system's ways to show both; `guess`: the scale of the monitor it is likely to open on.
    fn window_attributes(
        &self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        size: winit::dpi::Size,
        guess: Scale,
        on_top: bool,
    ) -> WindowAttributes {
        let slot = self.forms.get(id).expect("open form");
        let fw = slot.root.window().cloned().unwrap_or_default();
        let owner = slot.owner.and_then(|o| self.windows.get(&o));
        // only the attributes of X11 and Wayland ask the event loop and the scale
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        let _ = (el, guess);
        #[cfg(target_family = "wasm")]
        let _ = owner;
        #[allow(unused_mut)]
        let mut attrs = WindowAttributes::default()
            .with_title(fw.caption.as_str())
            .with_surface_size(size)
            .with_resizable(
                matches!(fw.border, Border::Resizable | Border::ResizableToolWindow)
                    || fix_later(el, fw.border),
            )
            .with_decorations(fw.border != Border::None)
            .with_enabled_buttons(window_buttons(&fw.buttons, fw.border))
            .with_visible(false);
        if on_top {
            attrs = attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
        }
        // the frame light or dark as the program draws
        if let Some(a) = self.appearance {
            attrs = attrs.with_theme(frame_theme(a, crate::color::dark()));
        }
        // Windows: owned by the owner's window, which `sysmenu` sets once it is made; drops come
        // through our own drop target (ole_drop), with text and positions; the wheel in notches,
        // not in the system's lines (WHEEL_LINES).
        #[cfg(windows)]
        {
            let owner_hwnd = owner.and_then(|o| hwnd(&*o.window));
            let win = super::sysmenu::attributes(owner_hwnd.is_some())
                .with_drag_and_drop(false)
                .with_use_system_scroll_speed(false);
            attrs = attrs.with_platform_attributes(Box::new(win));
        }
        // macOS: a child window of its owner's, kept above it (it moves along with it)
        #[cfg(target_os = "macos")]
        {
            use winit::raw_window_handle::HasWindowHandle;
            if let Some(handle) = owner.and_then(|o| o.window.window_handle().ok()) {
                // SAFETY: the handle is the owner's window, which exists while this one is
                // made.
                attrs = unsafe { attrs.with_parent_window(Some(handle.as_raw())) };
            }
        }
        // The desktop file the window belongs to (its icon in the title bar and the task bar):
        // Wayland's app ID and X11's WM_CLASS name it, "paxon" (paxon.desktop). Without it KDE
        // shows the Wayland logo.
        // X11: owned windows are dialogs (tool windows utility windows); below they are made
        // transient for their owner. Wayland: the owner's window is the parent
        // (`xdg_toplevel.set_parent`), the compositor keeps the window above it; a modal form is
        // a modal dialog (`xdg-dialog-v1`) where the compositor knows that protocol, otherwise
        // winit makes a window with that parent.
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::wayland::{ActiveEventLoopExtWayland, WindowAttributesWayland};
            use winit::platform::x11::{WindowAttributesX11, WindowType};
            use winit::raw_window_handle::HasWindowHandle;
            // the program's own icon as well, which also holds where no desktop file is
            // installed (AppImage)
            if fw.border != Border::Dialog
                && let Some(icon) = super::window_icon()
            {
                attrs = attrs.with_window_icon(Some(icon));
            }
            attrs = if el.is_wayland() {
                // (on X11 a parent would make it a child window inside the owner)
                if let Some(handle) = owner.and_then(|o| o.window.window_handle().ok()) {
                    // SAFETY: the handle is the owner's window, of this event loop, which
                    // exists while this one is made.
                    attrs = unsafe { attrs.with_parent_window(Some(handle.as_raw())) };
                    if slot.modal {
                        attrs = attrs
                            .with_window_type(winit::window::WindowType::Dialog)
                            .with_modal(true);
                    }
                }
                attrs.with_platform_attributes(Box::new(
                    WindowAttributesWayland::default().with_name("paxon", "paxon"),
                ))
            } else {
                // X11: a stored place as the window's position from the start. Only then does
                // winit mark it as the user's position (USPosition in WM_NORMAL_HINTS); without
                // it many window managers place the window themselves and ignore the move
                // below. That move sets the exact place (on a monitor that is there).
                if let Some((x, y)) = fw.placement.saved() {
                    let s = fw.placement.saved_scale().unwrap_or(guess);
                    attrs = attrs.with_position(PhysicalPosition::new(s.px(x), s.px(y)));
                }
                let mut x11 = WindowAttributesX11::default().with_name("paxon", "paxon");
                if owner.is_some() {
                    let kind = match fw.border {
                        Border::ToolWindow | Border::ResizableToolWindow => WindowType::Utility,
                        _ => WindowType::Dialog,
                    };
                    x11 = x11.with_x11_window_type(vec![kind]);
                }
                attrs.with_platform_attributes(Box::new(x11))
            };
        }
        attrs
    }

    /// Places the new window of form `id`: at its stored place, as its placement says, or as a
    /// share of the work area of `monitor`. Returns the outer size of that share, if it is one.
    fn place_window(
        &self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        window: &dyn Window,
        monitor: Option<&winit::monitor::MonitorHandle>,
        scale: Scale,
        guess: Scale,
    ) -> Option<PhysicalSize<u32>> {
        let slot = self.forms.get(id).expect("open form");
        let fw = slot.root.window().cloned().unwrap_or_default();
        let owner = slot.owner.and_then(|o| self.windows.get(&o));
        let mut wanted_outer = None;
        let outer = window.outer_size();
        let position = fw.placement;
        // where a window centred over the main window goes, else the monitor of its owner
        let over_main = match position {
            Placement::CenterOnMain => self.windows.get(&self.main),
            _ => None,
        };
        let at_main = over_main.and_then(|m| m.window.current_monitor());
        let screen = at_main.as_ref().or(monitor).and_then(|m| monitor_rect(el, m));
        // a form without a window yet (opened in AppEvent::Starting): where it will be, at its
        // stored position or else (roughly) in the middle of the screen
        let planned = |f: FormId| {
            let s = self.forms.get(f)?;
            let b = form_border(&s.root);
            let o = s.root.window()?;
            if let Placement::WorkArea { num, den } = o.placement {
                return work_area(screen).map(|a| share_of(a, num, den));
            }
            let (w, h) = o.outer_size.unwrap_or((s.root.rect.w + 2 * b, s.root.rect.h + 2 * b));
            let (w, h) = (scale.px(w), scale.px(h));
            let (x, y) = match o.placement.saved() {
                Some((x, y)) => {
                    let s = o.placement.saved_scale().unwrap_or(scale);
                    (s.px(x), s.px(y))
                }
                None => {
                    let s = screen?;
                    (s.x + (s.w - w) / 2, s.y + (s.h - h) / 2)
                }
            };
            Some(ScreenRect::new(x, y, w, h))
        };
        let main = match self.windows.get(&self.main) {
            Some(m) => outer_rect(&*m.window),
            None => planned(self.main),
        };
        let owner_rect = match (owner, slot.owner) {
            (Some(o), _) => outer_rect(&*o.window),
            (None, Some(o)) => planned(o),
            (None, None) => None,
        };
        // a share of the work area: that outer size with the real frame, centred on it
        if let Placement::WorkArea { num, den } = position
            && let Some(r) = work_area(screen).map(|a| share_of(a, num, den))
        {
            wanted_outer = Some(PhysicalSize::new(r.w.max(1) as u32, r.h.max(1) as u32));
            let inner = window.surface_size();
            let frame_w = outer.width.saturating_sub(inner.width) as i32;
            let frame_h = outer.height.saturating_sub(inner.height) as i32;
            let (iw, ih) = ((r.w - frame_w).max(1) as u32, (r.h - frame_h).max(1) as u32);
            // Wayland: in pixels of the window's scale now, which becomes the monitor's only once
            // it is shown on it; a size in the monitor's pixels would grow by that factor
            let (iw, ih) = if cfg!(windows) {
                (iw, ih)
            } else {
                let k = |v: u32| (v as u64 * scale.dpi() as u64 / guess.dpi() as u64) as u32;
                (k(iw), k(ih))
            };
            let _ = window.request_surface_size(PhysicalSize::new(iw, ih).into());
            window.set_outer_position(position_there(r.x, r.y, guess));
        }
        let outer = (outer.width as i32, outer.height as i32);
        // a stored place: at the scale stored with it (without one: that of the monitor it
        // was stored on, as far as the position tells), else on the monitor nearest to it
        let monitors: Vec<(ScreenRect, Scale)> = match position.saved() {
            Some(_) => el
                .available_monitors()
                .filter_map(|m| Some((monitor_rect(el, &m)?, display_scale(el, m.scale_factor()))))
                .collect(),
            None => Vec::new(),
        };
        let place_scale = match position.saved() {
            Some((x, y)) => saved_scale(x, y, position.saved_scale(), scale, &monitors),
            None => scale,
        };
        // the scale the window has once it is there: it grows or shrinks with the move to a
        // monitor of another scale, its corner stays
        let mut there = match (position, over_main, owner) {
            (Placement::Saved { .. }, ..) => place_scale,
            (Placement::CenterOnMain, Some(w), _) | (Placement::CenterOnOwner, _, Some(w)) => {
                w.scale
            }
            _ => guess,
        };
        if let Some((mut x, mut y)) =
            place(position, size_there(outer, scale, there), place_scale, owner_rect, main, screen)
        {
            if position.saved().is_some() {
                let rects: Vec<ScreenRect> = monitors.iter().map(|&(m, _)| m).collect();
                // Windows: the side of the frame, its invisible resize border included, may
                // stick out (a window at the screen's edge or snapped begins left of it)
                let frame = if cfg!(windows) {
                    (outer.0 - window.surface_size().width as i32).max(0) / 2
                } else {
                    0
                };
                let (px, py) = (x, y);
                (x, y) = onto_monitor(ScreenRect::new(x, y, outer.0, outer.1), &rects, frame);
                if (x, y) != (px, py) {
                    there = scale_at(x, y, &monitors).unwrap_or(there);
                }
            }
            window.set_outer_position(position_there(x, y, there));
        }
        wanted_outer
    }

    /// Calls the program for form `id`.
    pub(super) fn call(&mut self, id: FormId, event: AppEvent) -> Flow {
        let mut cx = Context {
            forms: &mut self.forms,
            fonts: self.fonts,
            form: id,
            windows: Some(&mut self.windows),
        };
        #[cfg(target_family = "wasm")]
        if let AppEvent::Control(e) = &event {
            super::web::begins(id, e);
        }
        let flow = (self.handler)(&mut cx, event);
        #[cfg(target_family = "wasm")]
        super::web::ended();
        // the program may have removed controls the mouse or the focus was on
        for s in &mut self.forms.slots {
            s.interaction.validate(&s.root);
        }
        flow
    }

    /// Takes the appearance `a`: the colours light or dark, the frames of the windows alike,
    /// every window painted again.
    pub(super) fn set_appearance(&mut self, el: &dyn ActiveEventLoop, a: Appearance) {
        self.appearance = Some(a);
        let dark = match a {
            Appearance::Light => false,
            Appearance::Dark => true,
            Appearance::System => self.system_dark(el),
        };
        self.draw_dark(a, dark);
    }

    /// Whether the system is set to dark colours: as winit tells (Windows, macOS), on Linux as
    /// the desktop's colour scheme says; light where nothing tells.
    fn system_dark(&self, el: &dyn ActiveEventLoop) -> bool {
        match el.system_theme() {
            Some(t) => t == Theme::Dark,
            #[cfg(all(unix, not(target_os = "macos")))]
            None => {
                let proxy = self.proxy.clone();
                crate::desktop::dark::ask(move || proxy.wake_up())
            }
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            None => false,
        }
    }

    /// The desktop's answer came after the windows were drawn (`system_dark`).
    #[cfg(all(unix, not(target_os = "macos")))]
    pub(super) fn dark_answered(&mut self, el: &dyn ActiveEventLoop) {
        if self.appearance == Some(Appearance::System)
            && el.system_theme().is_none()
            && let Some(dark) = crate::desktop::dark::known().filter(|&d| d != crate::color::dark())
        {
            self.draw_dark(Appearance::System, dark);
        }
    }

    /// Draws in the dark or the light colours, the frames as the appearance `a` says.
    fn draw_dark(&mut self, a: Appearance, dark: bool) {
        crate::color::set_dark(dark);
        #[cfg(target_family = "wasm")]
        super::web::set_dark(dark);
        let theme = frame_theme(a, dark);
        for w in self.windows.values_mut() {
            w.window.set_theme(theme);
            w.redraw();
        }
    }

    /// The system's colours changed (Windows, macOS): followed if the program draws as the
    /// system is set.
    pub(super) fn system_theme_changed(&mut self, theme: Theme) {
        if self.appearance == Some(Appearance::System) {
            crate::color::set_dark(theme == Theme::Dark);
            #[cfg(target_family = "wasm")]
            super::web::set_dark(theme == Theme::Dark);
            self.windows.values_mut().for_each(FormWindow::redraw);
        }
    }

    /// Carries out what the program asked for: windows for new forms, closes (reporting each
    /// closed form to its owner, which may ask for more), and which windows take input.
    pub(super) fn settle(&mut self, el: &dyn ActiveEventLoop) {
        if let Some(a) = self.forms.appearance.take() {
            self.set_appearance(el, a);
        }
        // Before any window goes. A window opened or closed by itself (a download is ready)
        // must not take the keyboard from another program: winit gets past the system's guard
        // against that. The program asks for attention instead.
        let active = self.is_active();
        'settle: loop {
            let mut new: Vec<FormId> = self
                .forms
                .slots
                .iter()
                .map(|s| s.id)
                .filter(|id| !self.windows.contains_key(id))
                .collect();
            // forms opened before the main window has one (AppEvent::Starting): theirs come
            // first and are drawn at once (the splash screen)
            let early = self.startup != Startup::Running;
            new.sort_by_key(|&id| id == self.main);
            for id in new {
                // the forms of `Starting` are drawn; the rest of the start before the main
                // window (what it opened or closed is looked at again)
                if id == self.main && self.startup == Startup::Preparing {
                    // the forms closed meanwhile go first (a window of a step of the start)
                    if !self.forms.closing.is_empty() {
                        break;
                    }
                    self.startup = Startup::Prepared;
                    if let Flow::Close(r) = self.call(id, AppEvent::Preparing) {
                        self.forms.request_close(id, r);
                    }
                    // the forms opened now get their windows first, then it comes again
                    if std::mem::take(&mut self.forms.prepare_again) {
                        self.startup = Startup::Preparing;
                    }
                    continue 'settle;
                }
                // a window about to come to the front (a note clicked on, a second start of the
                // program) takes the focus in any case, and with it what opens meanwhile
                let take = active || !self.forms.front.is_empty();
                if let Err(e) = self.open_window(el, id, take) {
                    self.error = Some(e);
                    el.exit();
                    return;
                }
                if !take {
                    self.forms.ask_attention(id);
                }
                if id == self.main {
                    self.startup = Startup::Running;
                } else if early {
                    self.paint(id);
                }
            }
            let Some(closed) = self.forms.settle_close() else { break };
            let owner = closed.last().and_then(|c| c.owner);
            // whether the user is in another window of the program, which goes on having the
            // keys when a window closes by itself (a transfer is through)
            let gone = |id: FormId| closed.iter().any(|c| c.id == id);
            let had_focus =
                self.windows.iter().any(|(&id, w)| gone(id) && (w.focused || w.window.has_focus()));
            let elsewhere = !had_focus
                && self
                    .windows
                    .iter()
                    .any(|(&id, w)| w.focused && !gone(id) && self.forms.blocker(id).is_none());
            // enable the owner before its dialog goes, so that Windows activates it
            self.update_blocked();
            let mut notify = Vec::new();
            for mut c in closed {
                if let Some(w) = self.windows.remove(&c.id) {
                    w.store_placement(&mut c.root);
                    self.ids.remove(&w.window.id());
                    #[cfg(target_family = "wasm")]
                    super::web::close(c.id);
                }
                if c.id == self.main {
                    self.result = Some((c.result, c.root));
                } else {
                    notify.push(c);
                }
            }
            if self.result.is_some() {
                el.exit();
                return;
            }
            if let Some(o) = owner {
                let next = self.forms.blocker(o).unwrap_or(o);
                if !active && self.forms.front.is_empty() {
                    self.forms.ask_attention(next);
                } else if !elsewhere && let Some(w) = self.windows.get(&next) {
                    to_front(&*w.window, next);
                }
            }
            for c in notify {
                let Some((o, ev)) = c.report(&self.forms) else { continue };
                if let Flow::Close(r) = self.call(o, ev) {
                    self.forms.request_close(o, r);
                }
            }
        }
        // the program is active while one of its windows has the focus
        let active = self.windows.values().any(|w| w.focused);
        for (id, when) in std::mem::take(&mut self.forms.flash) {
            if let Some(w) = self.windows.get(&id)
                && flashes(when, w.window.is_minimized() == Some(true), active)
            {
                w.window.request_user_attention(Some(UserAttentionType::Informational));
            }
        }
        for id in std::mem::take(&mut self.forms.restore) {
            if let Some(w) = self.windows.get(&id)
                && w.window.is_minimized() == Some(true)
            {
                w.window.set_minimized(false);
            }
        }
        for id in std::mem::take(&mut self.forms.sized) {
            if let (Some(s), Some(w)) = (self.forms.get(id), self.windows.get(&id)) {
                let (cw, ch) = (s.root.rect.w + 2 * w.border, s.root.rect.h + 2 * w.border);
                let size = PhysicalSize::<u32>::from(w.scale.size(cw as u32, ch as u32));
                if w.window.surface_size() != size {
                    let _ = w.window.request_surface_size(size.into());
                }
            }
        }
        for id in std::mem::take(&mut self.forms.topped) {
            let on =
                self.forms.get(id).and_then(|s| s.root.window()).is_some_and(|w| w.stay_on_top);
            if let Some(w) = self.windows.get_mut(&id) {
                w.on_top = on;
                w.window.set_window_level(if on {
                    winit::window::WindowLevel::AlwaysOnTop
                } else {
                    winit::window::WindowLevel::Normal
                });
            }
        }
        for id in std::mem::take(&mut self.forms.front) {
            if let Some(w) = self.windows.get(&id) {
                to_front(&*w.window, id);
            }
        }
        self.update_blocked();
    }

    /// Windows under a modal dialog lose the mouse's hot and pressed state and take no input.
    fn update_blocked(&mut self) {
        for (&id, f) in self.windows.iter_mut() {
            let blocked = self.forms.blocker(id).is_some();
            if f.blocked == blocked {
                continue;
            }
            f.blocked = blocked;
            // what the page asked of it meanwhile comes now
            #[cfg(target_family = "wasm")]
            if !blocked {
                super::web::wake();
            }
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowExtWindows;
                f.window.set_enable(!blocked);
            }
            if blocked && let Some(s) = self.forms.get_mut(id) {
                s.interaction.blocked(&mut s.root, self.fonts);
                f.alt_alone = false;
            }
            f.redraw();
        }
    }

    /// The windows of the forms that may have changed since they were drawn (`Forms::get_mut`)
    /// are drawn anew.
    pub(super) fn redraw_changed(&mut self) {
        for (&id, f) in &mut self.windows {
            if self.forms.get(id).is_some_and(|s| s.changed) {
                f.redraw();
            }
        }
    }

    /// Brings the dialog that blocks a form to the front.
    fn focus_blocker(&self, blocker: FormId) {
        if let Some(w) = self.windows.get(&blocker) {
            to_front(&*w.window, blocker);
        }
    }

    /// Passes the events of form `id`'s controls to the program; closes the form on
    /// `Event::Close` or `Flow::Close`.
    pub(super) fn dispatch(&mut self, el: &dyn ActiveEventLoop, id: FormId, events: Vec<Event>) {
        for event in events {
            if self.forms.get(id).is_none() || self.forms.closing.iter().any(|&(c, _)| c == id) {
                break;
            }
            // a console's text dragged out: the drag runs here and is not an event of the program
            if let Event::DragText(_, text) = event {
                self.drag_out(id, &text);
                continue;
            }
            let close = if let Event::Close(r) = event { Some(r) } else { None };
            let flow = self.call(id, AppEvent::Control(event));
            if let Some(r) = closes(flow, close) {
                self.forms.request_close(id, r);
            }
        }
        self.settle(el);
        self.redraw_changed();
    }

    /// Repaints after input and hands the events on (the controls' state may have changed).
    pub(super) fn after_input(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        mut events: Vec<Event>,
    ) {
        // `Exit` and `Enter` of the controls the input moved the focus from and to, before
        // the input's events
        if let Some(s) = self.forms.get_mut(id) {
            let moved = s.interaction.focus_moved(&s.root);
            events.splice(0..0, moved);
        }
        if events.is_empty() {
            if let Some(f) = self.windows.get_mut(&id) {
                f.redraw();
            }
        } else {
            self.dispatch(el, id, events);
        }
    }

    pub(super) fn paint(&mut self, id: FormId) {
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        f.redraw = false;
        let blink = std::mem::take(&mut f.blink);
        paint_form(self.fonts, s, f, blink);
    }

    /// The window's client area changed: the form takes the new logical size.
    pub(super) fn resize(&mut self, id: FormId, size: PhysicalSize<u32>) {
        let (Some(s), Some(f)) = (self.forms.get_mut(id), self.windows.get_mut(&id)) else {
            return;
        };
        if size.width == 0 || size.height == 0 {
            return; // minimised
        }
        let sc = f.scale;
        let inside = |n: u32| (sc.logical(n.min(i32::MAX as u32) as i32) - 2 * f.border).max(1);
        s.root.set_size(inside(size.width), inside(size.height), self.fonts);
        f.update_cursor(&s.root, &s.interaction, self.fonts);
        f.redraw();
    }

    pub(super) fn key(&mut self, el: &dyn ActiveEventLoop, id: FormId, event: KeyEvent) {
        let (Some(s), Some(f)) = (self.forms.get_mut(id), self.windows.get_mut(&id)) else {
            return;
        };
        let mods = f.mods;
        if event.state != ElementState::Pressed {
            // Alt pressed and released alone: menu mode
            if event.logical_key == WKey::Named(NamedKey::Alt)
                && std::mem::take(&mut f.alt_alone)
                && s.interaction.alt_tap(&mut s.root, self.fonts)
            {
                f.redraw();
            }
            // buttons click when Space is released
            if let Some(k) = named_key(&event.logical_key) {
                let events = s.interaction.key_up(&mut s.root, k);
                self.after_input(el, id, events);
            }
            return;
        }
        if !matches!(event.logical_key, WKey::Named(NamedKey::Alt | NamedKey::AltGraph)) {
            f.alt_alone = false;
        }
        f.restart_caret();
        let named = named_key(&event.logical_key).or_else(|| left_of_one(event.physical_key, mods));
        // A held Escape would close a dialog and open the next one (`key_preview`) many times a
        // second, a held F1 as many pages of the handbook: only the first press counts.
        if event.repeat && matches!(named, Some(Key::Escape | Key::F(1))) {
            return;
        }
        // `key_preview`, and F1 (help) on every form: the form's `AppEvent::KeyDown` first (not
        // while a menu is open)
        if (named == Some(Key::F(1)) || s.root.window().is_some_and(|w| w.key_preview))
            && !s.interaction.menus.is_active()
            && let Some(k) = named.or_else(|| shortcut_char(&event).map(Key::Char))
        {
            match self.call(id, AppEvent::KeyDown(k, mods)) {
                f if used_up(f) => {
                    self.settle(el);
                    self.redraw_changed();
                    return;
                }
                Flow::Continue | Flow::UsedUp | Flow::StayOpen | Flow::TakeDrop => {}
                Flow::Close(r) => {
                    self.forms.request_close(id, r);
                    self.settle(el);
                    return;
                }
            }
            self.settle(el);
            if self.forms.blocker(id).is_some() {
                return; // the key opened a dialog
            }
        }
        let (Some(s), Some(_)) = (self.forms.get_mut(id), self.windows.get(&id)) else { return };
        let (root, ia, fonts) = (&mut s.root, &mut s.interaction, self.fonts);
        let text = if text_allowed(mods) {
            event.text.as_deref().map(printable).unwrap_or_default()
        } else {
            String::new()
        };
        let mut events = Vec::new();
        if let Some(k) = named {
            events.extend(ia.key_down(root, fonts, k, mods));
        } else if (mods.ctrl || mods.alt)
            && text.is_empty()
            && let Some(c) = shortcut_char(&event)
        {
            events.extend(ia.key_down(root, fonts, Key::Char(c), mods));
        }
        if !text.is_empty() {
            events.extend(ia.text(root, fonts, &text));
        }
        self.after_input(el, id, events);
    }

    /// The mouse wheel turned by `notches` (> 0 away from the user). With Ctrl (Cmd on macOS) a
    /// form with `key_preview` gets `AppEvent::ZoomWheel` first; otherwise, or when the
    /// program lets it pass, the control under the mouse scrolls.
    pub(super) fn wheel(&mut self, el: &dyn ActiveEventLoop, id: FormId, notches: f64) {
        let (Some(s), Some(f)) = (self.forms.get_mut(id), self.windows.get_mut(&id)) else {
            return;
        };
        let zoom = f.mods.ctrl
            && s.root.window().is_some_and(|w| w.key_preview)
            && !s.interaction.menus.is_active();
        let lines = if zoom {
            f.zoom += notches;
            let n = f.zoom.trunc();
            f.zoom -= n;
            if n == 0.0 {
                return;
            }
            match self.call(id, AppEvent::ZoomWheel(n as i32)) {
                f if used_up(f) => {
                    self.settle(el);
                    self.redraw_changed();
                    return;
                }
                Flow::Continue | Flow::UsedUp | Flow::StayOpen | Flow::TakeDrop => {}
                Flow::Close(r) => {
                    self.forms.request_close(id, r);
                    self.settle(el);
                    return;
                }
            }
            self.settle(el);
            n * WHEEL_LINES
        } else {
            f.zoom = 0.0;
            f.wheel += notches * WHEEL_LINES;
            let lines = f.wheel.trunc();
            f.wheel -= lines;
            lines
        };
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        if lines != 0.0
            && let Some((x, y)) = f.mouse
        {
            let answer = s.interaction.wheel(&mut s.root, self.fonts, x, y, lines as i32);
            if answer.repaint || answer.handled {
                self.after_input(el, id, answer.events);
            }
        }
    }

    /// Input to a form under a modal dialog: none reaches the controls; a click, key or close
    /// brings the dialog to the front. Returns whether the event is used up.
    pub(super) fn blocked_event(
        &mut self,
        blocker: FormId,
        id: FormId,
        event: &WindowEvent,
    ) -> bool {
        let Some(f) = self.windows.get_mut(&id) else { return true };
        match event {
            WindowEvent::CloseRequested => self.focus_blocker(blocker),
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: ButtonSource::Mouse(_),
                ..
            }
            | WindowEvent::KeyboardInput {
                event: KeyEvent { state: ElementState::Pressed, .. },
                ..
            } => self.focus_blocker(blocker),
            WindowEvent::PointerMoved { position, source: PointerSource::Mouse, .. }
            | WindowEvent::PointerEntered { position, kind: PointerKind::Mouse, .. } => {
                f.mouse = Some(f.logical(*position));
                f.last_mouse = f.logical(*position);
            }
            WindowEvent::PointerLeft { kind: PointerKind::Mouse, .. } => f.mouse = None,
            WindowEvent::ModifiersChanged(m) => {
                f.mods = mods_of(m.state());
                f.alt_alone = false;
            }
            WindowEvent::PointerButton { .. }
            | WindowEvent::PointerMoved { .. }
            | WindowEvent::PointerEntered { .. }
            | WindowEvent::PointerLeft { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::KeyboardInput { .. }
            | WindowEvent::Ime(_) => {}
            WindowEvent::Focused(true) => {
                f.set_focused(true);
                self.focus_blocker(blocker);
            }
            _ => return false,
        }
        true
    }
}

/// The window of form `id` comes to the front and gets the focus.
fn to_front(window: &dyn Window, id: FormId) {
    #[cfg(target_family = "wasm")]
    {
        let _ = window;
        super::web::focus(id);
    }
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = id;
        window.focus_window();
    }
}

/// Lets the window take input from an IME, as winit 0.30's `set_ime_allowed(true)` did: with
/// the area of the caret (where the candidate window goes), given at each paint.
fn enable_ime(window: &dyn Window) {
    use winit::dpi::{LogicalPosition, LogicalSize};
    use winit::window::{
        ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData,
    };
    let caps = ImeCapabilities::new().with_hint_and_purpose().with_cursor_area();
    let data = ImeRequestData::default()
        .with_hint_and_purpose(ImeHint::NONE, ImePurpose::Normal)
        .with_cursor_area(LogicalPosition::new(0, 0).into(), LogicalSize::new(0, 0).into());
    if let Some(request) = ImeEnableRequest::new(caps, data) {
        let _ = window.request_ime_update(ImeRequest::Enable(request));
    }
}

/// The theme of the windows' frames for appearance `a` (`dark`: the colours drawn): None
/// follows the system where winit can (and then tells of changes); on Linux, where it cannot,
/// the frames take the colours drawn.
fn frame_theme(a: Appearance, dark: bool) -> Option<Theme> {
    match a {
        Appearance::Light => Some(Theme::Light),
        Appearance::Dark => Some(Theme::Dark),
        Appearance::System if cfg!(any(windows, target_os = "macos", target_family = "wasm")) => {
            None
        }
        Appearance::System => Some(if dark { Theme::Dark } else { Theme::Light }),
    }
}

/// Whether a window asked to flash `when` does: always while minimized; with
/// `Flash::Inactive` also while the program is not the `active` one.
fn flashes(when: Flash, minimized: bool, active: bool) -> bool {
    minimized || (when == Flash::Inactive && !active)
}

/// Sizes a new window: its client area `wanted`, or the form's outer size with the real frame,
/// and its smallest and largest size. Returns the outer size the form asks for, if any.
fn size_window(
    window: &dyn Window,
    fw: &crate::widget::Window,
    scale: Scale,
    wanted: PhysicalSize<u32>,
) -> Option<PhysicalSize<u32>> {
    if window.surface_size() != wanted {
        let _ = window.request_surface_size(wanted.into());
    }
    // a form given by its outer size: that size with the real frame, not the assumed one
    // (the form follows the window)
    let mut wanted_outer = None;
    if let Some((ow, oh)) = fw.outer_size {
        wanted_outer = Some(PhysicalSize::new(scale.px(ow) as u32, scale.px(oh) as u32));
        let (outer, inner) = (window.outer_size(), window.surface_size());
        let fw = outer.width.saturating_sub(inner.width) as i64;
        let fh = outer.height.saturating_sub(inner.height) as i64;
        let iw = (scale.px(ow) as i64 - fw).max(1) as u32;
        let ih = (scale.px(oh) as i64 - fh).max(1) as u32;
        if (iw, ih) != (inner.width, inner.height) {
            let _ = window.request_surface_size(PhysicalSize::new(iw, ih).into());
        }
    }
    // the smallest and the largest outer size (ptMinTrackSize, ptMaxTrackSize)
    let limit = |v: i32| (v > 0).then_some(v);
    let (min_w, min_h) = (limit(fw.min_width), limit(fw.min_height));
    let (max_w, max_h) = (limit(fw.max_width), limit(fw.max_height));
    if min_w.is_some() || min_h.is_some() || max_w.is_some() || max_h.is_some() {
        let (outer, inner) = (window.outer_size(), window.surface_size());
        let fw = outer.width.saturating_sub(inner.width) as i64;
        let fh = outer.height.saturating_sub(inner.height) as i64;
        let size = |v: Option<i32>, frame: i64, none: i64| {
            v.map_or(none, |v| (scale.px(v) as i64 - frame).max(1)) as u32
        };
        // in points: winit turns them into the pixels of the monitor the window is on, also
        // after it has moved to one of another scale
        let points = |w: u32, h: u32| {
            PhysicalSize::new(w, h).to_logical::<f64>(window.scale_factor()).into()
        };
        // never above the form's own size: Delphi's limits hold Windows' frame, which a
        // frame drawn by the program (Wayland) does not have
        if min_w.is_some() || min_h.is_some() {
            window.set_min_surface_size(Some(points(
                size(min_w, fw, 1).min(wanted.width),
                size(min_h, fh, 1).min(wanted.height),
            )));
        }
        if max_w.is_some() || max_h.is_some() {
            window.set_max_surface_size(Some(points(
                size(max_w, fw, 1 << 15),
                size(max_h, fh, 1 << 15),
            )));
        }
    }
    wanted_outer
}

#[cfg(test)]
mod flash_tests {
    use super::{Flash, flashes};

    #[test]
    fn a_window_flashes_when_minimized_or_for_an_inactive_program() {
        for when in [Flash::Minimized, Flash::Inactive] {
            assert!(flashes(when, true, true));
            assert!(flashes(when, true, false));
            assert!(!flashes(when, false, true));
        }
        // a station calling in while another program is in front
        assert!(flashes(Flash::Inactive, false, false));
        assert!(!flashes(Flash::Minimized, false, false));
    }
}
