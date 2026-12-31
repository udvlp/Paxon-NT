//! Files and text dragged onto a window from other programs: where they hover, whether the
//! form takes them there, and the drops, passed to the program. Text dragged onto an input
//! line goes into it (a rich edit is its own drop target). And the program's own drag of a
//! console's text out (Windows).

#[cfg(not(windows))]
use portable::time::Instant;
use winit::dpi::PhysicalPosition;
use winit::event_loop::ActiveEventLoop;

#[cfg(not(windows))]
use super::DRAG_POLL;
use super::forms::Context;
use super::host::Host;
#[cfg(windows)]
use super::placement::hwnd;
use super::{AppEvent, Flow, FormId};

impl<H: FnMut(&mut Context, AppEvent) -> Flow> Host<'_, H> {
    /// Files dropped on a window go to the program; not while a modal dialog blocks it.
    pub(super) fn pass_drops(&mut self, el: &dyn ActiveEventLoop) {
        let mut drops = Vec::new();
        for (&id, f) in self.windows.iter_mut() {
            if f.dropped.is_empty() {
                continue;
            }
            let files = std::mem::take(&mut f.dropped);
            let at = f.drop_at.take();
            if f.blocked {
                continue;
            }
            let target = match (at, self.forms.get(id)) {
                (Some((x, y)), Some(s)) => {
                    let menus = crate::menu::Menus::new(&s.root, self.fonts);
                    crate::interact::drop_target_at(&s.root, &menus, x, y)
                }
                _ => None,
            };
            drops.push((id, files, target));
        }
        if drops.is_empty() {
            return;
        }
        for (id, files, target) in drops {
            let _ = self.call(id, AppEvent::DroppedFiles { files, target });
        }
        self.settle(el);
        self.redraw_changed();
    }

    /// What is under (`x`, `y`) (physical pixels of the client area) of form `id` for a drop.
    fn drop_target(&self, id: FormId, x: i32, y: i32) -> Option<String> {
        let (f, s) = (self.windows.get(&id)?, self.forms.get(id)?);
        let (x, y) = f.logical(PhysicalPosition::new(x as f64, y as f64));
        let menus = crate::menu::Menus::new(&s.root, self.fonts);
        crate::interact::drop_target_at(&s.root, &menus, x, y)
    }

    /// The input line under (`x`, `y`) (physical pixels of the client area) of form `id`, if
    /// one is there and enabled: its path and the point in form coordinates.
    #[cfg(windows)]
    fn drop_input(&self, id: FormId, x: i32, y: i32) -> Option<(Vec<usize>, i32, i32)> {
        let (f, s) = (self.windows.get(&id)?, self.forms.get(id)?);
        let (x, y) = f.logical(PhysicalPosition::new(x as f64, y as f64));
        let path = crate::interact::drop_path_at(&s.root, x, y)?;
        let c = path.iter().try_fold(&s.root, |c, &i| c.children.get(i))?;
        (c.input_line().is_some() && c.enabled).then_some((path, x, y))
    }

    /// Whether form `id` takes a drop at (`x`, `y`) (physical pixels of the client area): an
    /// input line takes text; elsewhere the program decides (`AppEvent::DragOver`, which also
    /// sees the input lines, for its hover state).
    /// Text over an input line shows its drop caret at the char boundary there (RichEdit).
    #[cfg(windows)]
    fn takes_drop(&mut self, id: FormId, x: i32, y: i32, text: bool) -> (bool, Flow) {
        let target = self.drop_target(id, x, y);
        let flow = self.call(id, AppEvent::DragOver { target });
        let input = self.drop_input(id, x, y);
        let accepted = if input.is_some() { text } else { flow == Flow::TakeDrop };
        let caret = input.filter(|_| text);
        if let Some(s) = self.forms.get_mut(id) {
            let (path, lx, ly) = match &caret {
                Some((p, lx, ly)) => (Some(p.as_slice()), *lx, *ly),
                None => (None, 0, 0),
            };
            s.interaction.drag_over_input(&mut s.root, self.fonts, path, lx, ly);
        }
        (accepted, flow)
    }

    /// The drag has left form `id` (or was dropped on it): no drop caret; the program hears
    /// it (`AppEvent::DragLeave`).
    #[cfg(windows)]
    fn drag_left(&mut self, id: FormId) -> Flow {
        if let Some(s) = self.forms.get_mut(id) {
            s.interaction.drag_leave_inputs(&mut s.root);
        }
        self.call(id, AppEvent::DragLeave)
    }

    /// The form of the window `h` and whether a modal dialog blocks it.
    #[cfg(windows)]
    fn form_of(&self, h: isize) -> Option<(FormId, bool)> {
        let found = self.windows.iter().find(|(_, f)| hwnd(&*f.window) == Some(h));
        found.map(|(&id, f)| (id, f.blocked))
    }

    /// Drags `text` (a console's selection) out of the program with OLE, only to be copied;
    /// returns after the drop. The press that started it ends without a release. Over the
    /// program's own windows the forms decide at once as for other drags, and the drop caret
    /// shows; their drops arrive afterwards as drags from other programs do. The event loop
    /// waits meanwhile: the windows the drag is over are drawn at once, and a wake of the
    /// program (new output) is handed on after each move and the windows drawn
    /// (`IDropSource.GiveFeedback`), so that they keep up as in Delphi's modal drag loop.
    #[cfg(windows)]
    pub(super) fn drag_out(&mut self, id: FormId, text: &str) {
        use crate::ole_drop::DragCall;
        if let Some(s) = self.forms.get_mut(id) {
            s.interaction.cancel_press();
        }
        let mut judge = |call: DragCall| match call {
            DragCall::Over { hwnd: h, x, y, text } => match self.form_of(h) {
                Some((id, false)) => {
                    let accepted = self.takes_drop(id, x, y, text).0;
                    self.paint(id);
                    accepted
                }
                _ => false,
            },
            DragCall::Left { hwnd: h } => {
                if let Some((id, false)) = self.form_of(h) {
                    if let Flow::Close(r) = self.drag_left(id) {
                        self.forms.request_close(id, r);
                    }
                    self.paint(id);
                }
                false
            }
            DragCall::Feedback => {
                if self.woken.take() {
                    let main = self.main;
                    if let Flow::Close(r) = self.call(main, AppEvent::Wake) {
                        self.forms.request_close(main, r);
                    }
                    let ids: Vec<FormId> = self.windows.keys().copied().collect();
                    for id in ids {
                        self.paint(id);
                    }
                }
                false
            }
        };
        crate::ole_drop::drag_text(text, &mut judge);
    }

    /// Without OLE the program is no drag source: the text is not dragged.
    #[cfg(not(windows))]
    pub(super) fn drag_out(&mut self, id: FormId, text: &str) {
        let _ = (id, text);
    }

    /// Files dragged over a window from another program (winit's drag and drop): where the
    /// mouse is, again and again while the drag lasts (the window gets no mouse moves; asked
    /// of the system, else where winit last saw the drag), and that the drag has left; not
    /// while a modal dialog blocks the window. The answer of the program does not reach the
    /// other program here. Returns when to look again.
    #[cfg(not(windows))]
    pub(super) fn pass_hover(&mut self, el: &dyn ActiveEventLoop) -> Option<Instant> {
        let mut left = Vec::new();
        let mut over = Vec::new();
        for (&id, f) in self.windows.iter_mut() {
            if std::mem::take(&mut f.drag_left) {
                left.push(id);
            }
            if f.dragging && !f.blocked {
                let at = crate::desktop::pointer_in(&*f.window).or(f.drag_at);
                over.push((id, at.map(|p| (p.x.floor() as i32, p.y.floor() as i32))));
            }
        }
        if left.is_empty() && over.is_empty() {
            return None;
        }
        let mut events: Vec<(FormId, AppEvent)> =
            left.into_iter().map(|id| (id, AppEvent::DragLeave)).collect();
        for (id, at) in over {
            let target = at.and_then(|(x, y)| self.drop_target(id, x, y));
            events.push((id, AppEvent::DragOver { target }));
        }
        for (id, event) in events {
            if let Flow::Close(r) = self.call(id, event) {
                self.forms.request_close(id, r);
            }
        }
        self.settle(el);
        self.redraw_changed();
        self.windows.values().any(|f| f.dragging).then(|| Instant::now() + DRAG_POLL)
    }

    /// Drags from other programs (ole_drop) go to the program: where they are, whether it takes
    /// a drop there, and the drop itself; not while a modal dialog blocks the window.
    #[cfg(windows)]
    pub(super) fn pass_drags(&mut self, el: &dyn ActiveEventLoop) {
        use crate::ole_drop::{self, DragEvent};
        let events = ole_drop::take_events();
        if events.is_empty() {
            return;
        }
        for (h, event) in events {
            let found = self.windows.iter().find(|(_, f)| hwnd(&*f.window) == Some(h));
            let Some((&id, blocked)) = found.map(|(id, f)| (id, f.blocked)) else { continue };
            // (a drag that leaves after a dialog has opened still takes its drop caret along)
            if blocked && !matches!(event, DragEvent::Leave) {
                ole_drop::set_accepted(false);
                continue;
            }
            let flow = match event {
                DragEvent::Over { x, y, text } => {
                    let (accepted, flow) = self.takes_drop(id, x, y, text);
                    ole_drop::set_accepted(accepted);
                    flow
                }
                DragEvent::Leave => self.drag_left(id),
                DragEvent::Dropped { x, y, files, text } => {
                    if let Some(s) = self.forms.get_mut(id) {
                        s.interaction.drag_leave_inputs(&mut s.root);
                    }
                    let target = self.drop_target(id, x, y);
                    match (self.drop_input(id, x, y), text) {
                        // text on an input line goes into it; the program gets its events
                        (Some((path, lx, ly)), Some(text)) => {
                            let _ = self.call(id, AppEvent::DragLeave);
                            if let Some(s) = self.forms.get_mut(id) {
                                let events = s.interaction.drop_text(
                                    &mut s.root,
                                    self.fonts,
                                    &path,
                                    lx,
                                    ly,
                                    &text,
                                );
                                self.after_input(el, id, events);
                            }
                            Flow::Continue
                        }
                        (_, text) if files.is_empty() => match text {
                            Some(text) => self.call(id, AppEvent::DroppedText { text, target }),
                            None => Flow::Continue,
                        },
                        _ => self.call(id, AppEvent::DroppedFiles { files, target }),
                    }
                }
            };
            if let Flow::Close(r) = flow {
                self.forms.request_close(id, r);
            }
        }
        self.settle(el);
        self.redraw_changed();
    }
}

/// The path of a `file:` URI of a drop (`text/uri-list`), percent-decoded; None for other
/// URIs. The host may be empty or `localhost`.
#[cfg(any(not(windows), test))]
pub(super) fn file_path(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.trim().strip_prefix("file://")?;
    let path = match rest.find('/') {
        Some(0) => rest,
        Some(i) if rest[..i].eq_ignore_ascii_case("localhost") => &rest[i..],
        _ => return None,
    };
    let mut bytes = Vec::with_capacity(path.len());
    let mut it = path.bytes();
    while let Some(b) = it.next() {
        if b != b'%' {
            bytes.push(b);
            continue;
        }
        let hex = |c: Option<u8>| (c? as char).to_digit(16);
        match (hex(it.next()), hex(it.next())) {
            (Some(h), Some(l)) => bytes.push((h * 16 + l) as u8),
            _ => return None,
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(std::ffi::OsString::from_vec(bytes).into())
    }
    #[cfg(not(unix))]
    {
        Some(String::from_utf8(bytes).ok()?.into())
    }
}

#[cfg(test)]
mod uri_tests {
    use super::file_path;
    use std::path::PathBuf;

    #[test]
    fn file_uris_become_paths() {
        assert_eq!(file_path("file:///home/a/b.txt"), Some(PathBuf::from("/home/a/b.txt")));
        assert_eq!(file_path("file://localhost/tmp/x"), Some(PathBuf::from("/tmp/x")));
        assert_eq!(
            file_path("file:///home/a/Gr%C3%BC%C3%9Fe%20und%25.txt\r"),
            Some(PathBuf::from("/home/a/Grüße und%.txt"))
        );
        assert_eq!(file_path("file://other/tmp/x"), None);
        assert_eq!(file_path("https://example.org/x"), None);
        assert_eq!(file_path("file:///bad%2"), None);
    }
}
