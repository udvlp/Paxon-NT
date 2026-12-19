//! A window with its own title bar (`crate::titlebar`, the form's first child): made without
//! the system's caption, and the bar's parts passed on to the window. The caption moves the
//! window, a double click maximizes it and the right button opens the window menu; the
//! buttons minimize, maximize and close it; a symbol runs its action (`Event::Click`). Linux
//! has no frame at all then: the window's edges resize it.
//!
//! - Windows (from 10 on): the frame stays, `caption` takes the caption into the client area.
//! - macOS: the title bar is transparent over the content, which reaches up behind it; the
//!   traffic lights are the system's. Only as the window is made, so switched at the next
//!   start.
//! - Linux: no decorations (X11 and Wayland).

use crate::form::Control;
use crate::input::{Event, MouseButton, Source};
use crate::titlebar::{self, FrameStyle, Part};
use std::time::{Duration, Instant};
use winit::cursor::CursorIcon;
use winit::dpi::PhysicalPosition;
use winit::window::{ResizeDirection, Window, WindowAttributes};

use super::host::FormWindow;
#[cfg(windows)]
use super::placement::hwnd;

/// The longest time between the clicks of a double click on the caption.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// How far apart the clicks of a double click may be (logical pixels).
const DOUBLE_CLICK_ROOM: i32 = 4;

/// Whether windows of this system can have their own title bar.
pub(super) fn supported() -> bool {
    #[cfg(windows)]
    {
        super::caption::supported()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// The attributes of a window that is made with its own title bar.
pub(super) fn attributes(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesMacOS;
        let mac = WindowAttributesMacOS::default()
            .with_titlebar_transparent(true)
            .with_fullsize_content_view(true)
            .with_title_hidden(true);
        attrs.with_platform_attributes(Box::new(mac))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        attrs.with_decorations(false)
    }
    #[cfg(windows)]
    {
        attrs
    }
}

/// Gives the window its own title bar or the system's again, once it is made (`made`: just
/// made with [`attributes`]). False where that is not possible while the window is open
/// (macOS).
pub(super) fn set_own(window: &dyn Window, on: bool, made: bool) -> bool {
    #[cfg(windows)]
    {
        let _ = made;
        if let Some(h) = hwnd(window) {
            super::caption::set(h, on);
        }
        true
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if !made {
            window.set_decorations(!on);
        }
        true
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (window, on);
        made
    }
}

/// How much higher the client area is than winit counts it: a size asked of winit is that
/// much smaller (Windows, see `caption`).
pub(super) fn extra_height(window: &dyn Window) -> u32 {
    #[cfg(windows)]
    {
        hwnd(window).map_or(0, super::caption::extra)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        0
    }
}

fn direction(edge: (i8, i8)) -> Option<ResizeDirection> {
    Some(match edge {
        (-1, -1) => ResizeDirection::NorthWest,
        (0, -1) => ResizeDirection::North,
        (1, -1) => ResizeDirection::NorthEast,
        (-1, 0) => ResizeDirection::West,
        (1, 0) => ResizeDirection::East,
        (-1, 1) => ResizeDirection::SouthWest,
        (0, 1) => ResizeDirection::South,
        (1, 1) => ResizeDirection::SouthEast,
        _ => return None,
    })
}

impl FormWindow {
    /// Whether the window is drawn with the form's own title bar.
    fn framed<'a>(&self, root: &'a Control) -> Option<&'a titlebar::TitleBar> {
        root.title_bar().filter(|_| self.own_frame)
    }

    /// The window's edge at (`x`, `y`) that resizes it, on Linux with its own title bar.
    fn resize_edge_at(&self, root: &Control, x: i32, y: i32) -> Option<ResizeDirection> {
        let bar = self.framed(root)?;
        if bar.style != FrameStyle::Linux || bar.maximized || !self.window.is_resizable() {
            return None;
        }
        direction(titlebar::resize_edge(root.rect.w, root.rect.h, x, y)?)
    }

    /// The mouse moved to (`x`, `y`): the bar's part under it, the resize cursor at the edge.
    /// True if the bar is to be drawn anew.
    pub(super) fn frame_hover(&mut self, root: &mut Control, x: i32, y: i32) -> bool {
        if self.framed(root).is_none() {
            return false;
        }
        self.edge = self.resize_edge_at(root, x, y);
        let w = root.rect.w;
        let Some(bar) = root.title_bar_mut() else { return false };
        // held down, a part stays lit only while the mouse is on it
        let part = bar.part_at(w, x, y).filter(|_| self.edge.is_none());
        let hot = match bar.pressed {
            Some(p) => (part == Some(p)).then_some(p),
            None => part.filter(|&p| p != Part::Caption),
        };
        std::mem::replace(&mut bar.hot, hot) != hot
    }

    /// The mouse left the window. True if the bar is to be drawn anew.
    pub(super) fn frame_leave(&mut self, root: &mut Control) -> bool {
        self.edge = None;
        match root.title_bar_mut() {
            Some(bar) if bar.pressed.is_none() => bar.hot.take().is_some(),
            _ => false,
        }
    }

    /// The cursor at the window's edge (Linux), else none of the frame's.
    pub(super) fn frame_cursor(&self) -> Option<CursorIcon> {
        self.edge.map(CursorIcon::from)
    }

    /// A mouse button went down (`pressed`) or up at (`x`, `y`). None if the bar has nothing
    /// to do with it (the form gets it); else the events it gives the form (a symbol's
    /// action, closing the window).
    pub(super) fn frame_button(
        &mut self,
        root: &mut Control,
        x: i32,
        y: i32,
        button: MouseButton,
        pressed: bool,
    ) -> Option<Vec<Event>> {
        self.framed(root)?;
        let w = root.rect.w;
        if !pressed {
            let bar = root.title_bar_mut()?;
            let down = bar.pressed.take()?;
            let over = bar.part_at(w, x, y) == Some(down);
            bar.hot = over.then_some(down);
            return Some(if over { self.run(root, down) } else { Vec::new() });
        }
        if let Some(dir) = self.resize_edge_at(root, x, y) {
            if button == MouseButton::Left {
                let _ = self.window.drag_resize_window(dir);
            }
            return Some(Vec::new());
        }
        let bar = root.title_bar_mut()?;
        let part = bar.part_at(w, x, y)?;
        match (part, button) {
            (Part::Caption, MouseButton::Left) => {
                let now = Instant::now();
                let double = self.caption_click.take().is_some_and(|(at, cx, cy)| {
                    now - at <= DOUBLE_CLICK
                        && (cx - x).abs() <= DOUBLE_CLICK_ROOM
                        && (cy - y).abs() <= DOUBLE_CLICK_ROOM
                });
                if double {
                    self.toggle_maximized();
                } else {
                    self.caption_click = Some((now, x, y));
                    let _ = self.window.drag_window();
                }
            }
            (Part::Caption, MouseButton::Right) => {
                let s = self.scale;
                let at = PhysicalPosition::new(s.px(x), s.px(y));
                self.window.show_window_menu(at.into());
            }
            (_, MouseButton::Left) if part != Part::Caption => {
                bar.pressed = Some(part);
                bar.hot = Some(part);
            }
            _ => {}
        }
        Some(Vec::new())
    }

    /// Runs the part clicked: the window's buttons, a symbol's action.
    fn run(&mut self, root: &Control, part: Part) -> Vec<Event> {
        match part {
            Part::Minimize => self.window.set_minimized(true),
            Part::Maximize => self.toggle_maximized(),
            Part::Close => return vec![Event::Close(crate::widget::DialogResult::Cancel)],
            Part::Icon(i) => {
                let action = root.title_bar().and_then(|b| b.icons.get(i)).map(|i| &i.action);
                if let Some(a) = action.filter(|a| !a.is_empty()) {
                    return vec![Event::Click(Source::named(a.clone()))];
                }
            }
            Part::Caption => {}
        }
        Vec::new()
    }

    fn toggle_maximized(&self) {
        if self.window.is_resizable() {
            self.window.set_maximized(!self.window.is_maximized());
        }
    }

    /// Before the form is drawn: what the bar shows of the window (focus, maximized, the
    /// caption; on Windows the maximize button's state, which the system reports), and where
    /// its maximize button is (Windows' snap layouts).
    pub(super) fn frame_sync(&self, root: &mut Control) {
        if !self.own_frame {
            return;
        }
        root.caption_to_title_bar();
        let (focused, maximized) = (self.focused, self.window.is_maximized());
        let w = root.rect.w;
        let Some(bar) = root.title_bar_mut() else { return };
        bar.active = focused;
        bar.maximized = maximized;
        #[cfg(windows)]
        if let Some(h) = hwnd(&*self.window) {
            let button = bar.parts(w).into_iter().find(|(p, _)| *p == Part::Maximize);
            let s = self.scale;
            let px = button.map(|(_, r)| {
                let (x, y) = (s.px(r.x), s.px(r.y));
                crate::bitmap::Rect::new(x, y, s.px(r.right()) - x, s.px(r.bottom()) - y)
            });
            super::caption::set_max_button(h, px);
            // the system reports the mouse over that button
            let (hot, down) = super::caption::max_state(h);
            if hot {
                bar.hot = Some(Part::Maximize);
                bar.pressed = down.then_some(Part::Maximize);
            } else if bar.hot == Some(Part::Maximize) && bar.pressed.is_none() {
                bar.hot = None;
            }
        }
        #[cfg(not(windows))]
        let _ = w;
    }
}
