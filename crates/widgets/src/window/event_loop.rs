//! The event loop: winit's events for the host (window events, wake-ups, timers such as the
//! caret's blinking) and the entry points `run_app`, `run_app_with_waker` and `run`.

use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Event, MouseButton};
use crate::scale::Scale;
use crate::widget::DialogResult;
use portable::time::Instant;
use std::collections::HashMap;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{
    ButtonSource, ElementState, Ime, Modifiers, MouseScrollDelta, PointerKind, PointerSource,
    SurfaceSizeWriter, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use super::forms::{Context, Forms};
use super::host::{Host, Startup, is_maximized};
use super::input::{has_caret, mods_of, printable};
use super::{
    AppEvent, CARET_BLINK, Error, Flow, FormId, WHEEL_LINES, WHEEL_PIXELS_PER_LINE, Waker, Woken,
    display_scale, run_on_demand,
};

impl<H: FnMut(&mut Context, AppEvent) -> Flow> ApplicationHandler for Host<'_, H> {
    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.windows.is_empty() && self.result.is_none() && self.error.is_none() {
            let main = self.main;
            if let Flow::Close(r) = self.call(main, AppEvent::Starting) {
                self.forms.request_close(main, r);
            }
            self.settle(el);
        }
    }

    fn proxy_wake_up(&mut self, el: &dyn ActiveEventLoop) {
        #[cfg(target_family = "wasm")]
        self.page_requests(el);
        #[cfg(all(unix, not(target_os = "macos")))]
        self.dark_answered(el);
        #[cfg(not(target_family = "wasm"))]
        self.assist(el);
        // Without a pending `Waker::wake` the wake-up came from a drag over a window (the OLE
        // drop target), which `about_to_wait` passes on, or from a wake the program's own drag
        // already handed on: the program is not called and nothing is drawn again here.
        if !self.woken.take() {
            return;
        }
        let main = self.main;
        if self.forms.get(main).is_none() || self.result.is_some() {
            return;
        }
        if let Flow::Close(r) = self.call(main, AppEvent::Wake) {
            self.forms.request_close(main, r);
        }
        // before `can_create_surfaces` the windows do not exist yet; it settles then
        if !self.windows.is_empty() {
            self.settle(el);
            self.redraw_changed();
        }
    }

    fn window_event(&mut self, el: &dyn ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        // (what the page told before this event comes before it)
        #[cfg(target_family = "wasm")]
        self.page_requests(el);
        #[cfg(target_family = "wasm")]
        let Some(event) = super::web::as_mouse(event) else { return };
        // a press is where it says (a finger does not move there first, and browsers put moves
        // together)
        #[cfg(target_family = "wasm")]
        if let WindowEvent::PointerButton { device_id, position, primary, .. } = event {
            let source = PointerSource::Mouse;
            let moved = WindowEvent::PointerMoved { device_id, position, primary, source };
            self.window_event(el, window_id, moved);
        }
        let Some(&id) = self.ids.get(&window_id) else { return };
        if !self.windows.contains_key(&id) {
            return;
        }
        if let Some(b) = self.forms.blocker(id)
            && self.blocked_event(b, id, &event)
        {
            return;
        }
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        let (root, ia) = (&mut s.root, &mut s.interaction);
        match event {
            WindowEvent::CloseRequested => {
                self.dispatch(el, id, vec![Event::Close(DialogResult::Cancel)])
            }
            WindowEvent::RedrawRequested => self.paint(id),
            WindowEvent::SurfaceResized(size) => {
                f.fix_size();
                f.settle_frame();
                f.track_normal();
                f.moved();
                self.resize(id, size)
            }
            WindowEvent::Moved(_) => {
                f.settle_frame();
                f.track_normal();
                f.moved();
            }
            // Files dragged from another program (winit's drag and drop; on Windows the drop
            // target reports drags itself). Only file lists are taken, as Copy; where the drag
            // is, is looked at in about_to_wait.
            #[cfg(not(windows))]
            e @ (WindowEvent::DragEntered { .. }
            | WindowEvent::DragPosition { .. }
            | WindowEvent::DragLeft { .. }
            | WindowEvent::DragDropped { .. }
            | WindowEvent::DataTransferReceived { .. }) => self.drag_event(el, id, e),
            WindowEvent::ScaleFactorChanged { scale_factor, surface_size_writer } => {
                self.scale_changed(id, scale_factor, surface_size_writer)
            }
            WindowEvent::Focused(focused) => self.focus_changed(el, id, focused),
            WindowEvent::ThemeChanged(theme) => self.system_theme_changed(theme),
            WindowEvent::ModifiersChanged(m) => self.modifiers_changed(id, m),
            // the mouse only, as winit 0.30's cursor events (touch and pens came apart); winit
            // sends no move after an enter
            WindowEvent::PointerMoved { position, source: PointerSource::Mouse, .. }
            | WindowEvent::PointerEntered { position, kind: PointerKind::Mouse, .. } => {
                self.pointer_moved(el, id, position)
            }
            WindowEvent::PointerLeft { kind: PointerKind::Mouse, .. } => {
                f.mouse = None;
                if ia.mouse_leave(root) {
                    f.redraw();
                }
            }
            WindowEvent::PointerButton { state, button: ButtonSource::Mouse(button), .. } => {
                self.pointer_button(el, id, state, button)
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => {
                        p.y / f.window.scale_factor() / WHEEL_PIXELS_PER_LINE / WHEEL_LINES
                    }
                    _ => 0.0,
                };
                self.wheel(el, id, notches);
            }
            // winit invents presses for keys held while a window gets the focus; Windows sends
            // none (a dialog closed by a letter key would pass that letter to its owner)
            WindowEvent::KeyboardInput { is_synthetic: true, .. } => {}
            WindowEvent::KeyboardInput { event, .. } => self.key(el, id, event),
            WindowEvent::Ime(ime) => self.ime(el, id, ime),
            _ => {}
        }
    }

    /// Timers of every form; caret blinking while a window is active and a text control has
    /// the focus.
    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        self.pass_drops(el);
        #[cfg(windows)]
        if self.result.is_none() {
            self.pass_drags(el);
        }
        #[cfg(windows)]
        let mut next: Option<Instant> = None;
        #[cfg(not(windows))]
        let mut next = if self.result.is_none() { self.pass_hover(el) } else { None };
        let now = Instant::now();
        let focus_lost = std::mem::take(&mut self.focus_lost);
        let deactivated = program_deactivated(focus_lost, self.windows.values().map(|f| f.focused));
        self.active =
            still_active(self.active, deactivated, self.windows.values().any(|f| f.focused));
        let mut timed = Vec::new();
        for (&id, f) in self.windows.iter_mut() {
            let Some(s) = self.forms.slot(id) else { continue };
            if deactivated && (s.interaction.hint.cancel() | s.interaction.close_menus(&mut s.root))
            {
                f.redraw();
            }
            // submenus opening on hover, selection drags scrolling
            if s.interaction.deadline(&s.root, now).is_some_and(|d| d <= now) {
                let answer = s.interaction.tick(&mut s.root, self.fonts, now);
                if answer.repaint {
                    f.redraw();
                }
                if !answer.events.is_empty() {
                    timed.push((id, answer.events));
                }
            }
            let blinking = f.focused
                && s.interaction.focus.and_then(|id| s.root.by_id(id)).is_some_and(has_caret);
            if blinking && now >= f.next_blink {
                f.next_blink = now + CARET_BLINK;
                f.blink();
            }
            let own = [blinking.then_some(f.next_blink), s.interaction.deadline(&s.root, now)]
                .into_iter()
                .flatten()
                .min();
            next = [next, own].into_iter().flatten().min();
        }
        // events of timed work (a held arrow of an up-down control)
        for (id, events) in timed {
            self.dispatch(el, id, events);
        }
        el.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// The window events with more to do than a line or two.
impl<H: FnMut(&mut Context, AppEvent) -> Flow> Host<'_, H> {
    /// What the frames of the windows in the page and their text fields ask for.
    #[cfg(target_family = "wasm")]
    fn page_requests(&mut self, el: &dyn ActiveEventLoop) {
        use super::web::Request;
        for (id, request) in super::web::take() {
            if self.result.is_some() || !self.windows.contains_key(&id) {
                continue;
            }
            if self.forms.blocker(id).is_some() {
                // what the browser was asked for in this window (a file chosen) comes once the
                // dialog over it has closed
                if let Request::Again(_) = request {
                    super::web::keep(id, request);
                }
                continue;
            }
            match request {
                Request::Again(event) => {
                    super::web::repeats(true);
                    self.dispatch(el, id, vec![event]);
                    super::web::repeats(false);
                }
                Request::Close => self.dispatch(el, id, vec![Event::Close(DialogResult::Cancel)]),
                Request::Preedit(text, cursor) => self.ime(el, id, Ime::Preedit(text, cursor)),
                Request::Text(text) => self.ime(el, id, Ime::Commit(text)),
                Request::Dropped(files, x, y) => {
                    if let Some(f) = self.windows.get_mut(&id) {
                        f.dropped.extend(files);
                        let factor = f.window.scale_factor();
                        f.drop_at = Some(f.logical(PhysicalPosition::new(x * factor, y * factor)));
                    }
                }
            }
        }
    }

    /// The window moved to a monitor of another scale: the form keeps its size in points, a
    /// maximized window the size of the screen.
    fn scale_changed(
        &mut self,
        id: FormId,
        scale_factor: f64,
        mut surface_size_writer: SurfaceSizeWriter,
    ) {
        let (Some(s), Some(f)) = (self.forms.get(id), self.windows.get_mut(&id)) else {
            return;
        };
        let root = &s.root;
        let scale = display_scale(&*f.window, scale_factor);
        f.scale = scale;
        // told anew at the next paint, in the new pixels
        f.ime_area = None;
        let form = (root.rect.w.max(1) + 2 * f.border, root.rect.h.max(1) + 2 * f.border);
        match size_at_scale(is_maximized(&*f.window), scale, form) {
            Some(size) => {
                let _ = surface_size_writer.request_surface_size(size);
                f.redraw();
            }
            // the window hears of no new size if its pixels stay the same
            None => {
                let size = f.window.surface_size();
                self.resize(id, size);
            }
        }
    }

    /// Does what screen readers and the like have asked for: shows them a form, or does something
    /// to a control as mouse and keys would.
    #[cfg(not(target_family = "wasm"))]
    fn assist(&mut self, el: &dyn ActiveEventLoop) {
        use super::access::Ask;
        for (id, ask) in self.asks.take() {
            // (the program may have closed the form or opened a dialog over it at the one before)
            if self.result.is_some()
                || self.forms.blocker(id).is_some()
                || self.forms.closing.iter().any(|&(c, _)| c == id)
            {
                if let (Ask::Tree, Some(f)) = (&ask, self.windows.get_mut(&id)) {
                    f.redraw();
                }
                continue;
            }
            let fonts = self.fonts;
            let (Some(s), Some(f)) = (self.forms.get_mut(id), self.windows.get_mut(&id)) else {
                continue;
            };
            f.redraw();
            if let Ask::Act(request) = ask {
                f.restart_caret();
                let place = f.place(s);
                let (root, ia) = (&mut s.root, &mut s.interaction);
                if let Some(events) = crate::access::act(root, ia, fonts, &place, &request) {
                    self.after_input(el, id, events);
                }
            }
        }
    }

    /// The window got or lost the focus.
    fn focus_changed(&mut self, el: &dyn ActiveEventLoop, id: FormId, focused: bool) {
        let Some(f) = self.windows.get_mut(&id) else { return };
        f.set_focused(focused);
        // the hints go at once only when the program loses the focus
        // (`ApplicationDeactivate`), not when another of its windows gets it: the
        // `Focused(true)` of that one comes in the same batch, `about_to_wait` decides
        if !focused {
            self.focus_lost = true;
            // Alt+Tab: the Alt pressed for it is no tap of Alt
            f.alt_alone = false;
        }
        f.restart_caret();
        f.redraw();
        if focused && !self.forms.closing.iter().any(|&(c, _)| c == id) {
            if let Flow::Close(r) = self.call(id, AppEvent::Activated) {
                self.forms.request_close(id, r);
            }
            self.settle(el);
            self.redraw_changed();
        }
    }

    /// The modifier keys changed: Alt shows the access keys, a tap of Alt alone opens the menu.
    fn modifiers_changed(&mut self, id: FormId, m: Modifiers) {
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        let (root, ia) = (&mut s.root, &mut s.interaction);
        let (old, new) = (f.mods, mods_of(m.state()));
        f.mods = new;
        let mut repaint = false;
        if new.alt != old.alt {
            repaint |= ia.set_alt_held(root, new.alt);
        }
        // the tap itself is the release of the Alt key (`HostState::key`): the window
        // losing the focus releases the modifiers too, without a key event
        if new.alt && !old.alt {
            f.alt_alone = !new.ctrl && !new.shift;
        } else if new.ctrl || new.shift {
            f.alt_alone = false;
        }
        if repaint {
            f.redraw();
        }
    }

    /// The mouse moved in the window or entered it.
    fn pointer_moved(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        position: PhysicalPosition<f64>,
    ) {
        let fonts = self.fonts;
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        let (root, ia) = (&mut s.root, &mut s.interaction);
        let (x, y) = f.logical(position);
        if f.mouse != Some((x, y)) {
            f.mouse = Some((x, y));
            f.last_mouse = (x, y);
            let answer = ia.mouse_move(root, fonts, x, y);
            f.update_cursor(root, ia, fonts);
            ia.hint.set_cursor(f.cursor);
            if answer.repaint {
                f.redraw();
            }
            if !answer.events.is_empty() {
                self.after_input(el, id, answer.events);
            }
        }
    }

    /// A mouse button went down or up: the form's controls, then the form's `AppEvent::MouseDown` / `MouseUp`.
    fn pointer_button(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: FormId,
        state: ElementState,
        button: winit::event::MouseButton,
    ) {
        let fonts = self.fonts;
        let (Some(s), Some(f)) = (self.forms.get_mut(id), self.windows.get_mut(&id)) else {
            return;
        };
        let (root, ia) = (&mut s.root, &mut s.interaction);
        let button = match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Right => MouseButton::Right,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            _ => return,
        };
        let pressed = state == ElementState::Pressed;
        // a release outside the window still ends the capture
        let Some((x, y)) = f.mouse.or((!pressed).then_some(f.last_mouse)) else { return };
        let mods = f.mods;
        let events = if pressed {
            f.restart_caret();
            f.alt_alone = false;
            ia.mouse_down(root, fonts, x, y, button, mods)
        } else {
            ia.mouse_up(root, fonts, x, y, button, mods)
        };
        f.update_cursor(root, ia, fonts);
        // the form's `AppEvent::MouseDown` / `MouseUp`
        let form_event = root.mouse_events.then_some({
            if pressed {
                AppEvent::MouseDown(button, x, y)
            } else {
                AppEvent::MouseUp(button, x, y)
            }
        });
        self.after_input(el, id, events);
        if let Some(ev) = form_event
            && self.forms.get(id).is_some()
            && !self.forms.closing.iter().any(|&(c, _)| c == id)
        {
            if let Flow::Close(r) = self.call(id, ev) {
                self.forms.request_close(id, r);
            }
            if let Some(d) = self.forms.drag.take()
                && let Some(w) = self.windows.get(&d)
            {
                let _ = w.window.drag_window();
            }
            self.settle(el);
            self.redraw_changed();
        }
    }

    /// Input through the input method: the composition shown in place, then its text.
    fn ime(&mut self, el: &dyn ActiveEventLoop, id: FormId, ime: Ime) {
        let fonts = self.fonts;
        let (Some(s), Some(f)) = (self.forms.slot(id), self.windows.get_mut(&id)) else {
            return;
        };
        let (root, ia) = (&mut s.root, &mut s.interaction);
        match ime {
            Ime::Preedit(text, cursor) => {
                f.restart_caret();
                // winit gives the cursor as byte offsets into the composition
                let cursor = cursor.map(|(b, _)| text.get(..b).map_or(0, |s| s.chars().count()));
                if ia.set_preedit(root, &text, cursor) {
                    f.redraw();
                }
            }
            Ime::Commit(text) => {
                f.restart_caret();
                // winit 0.30 ended the composition with an empty preedit first; 0.31 does not
                if ia.set_preedit(root, "", None) {
                    f.redraw();
                }
                let text = printable(&text);
                if !text.is_empty() {
                    let events = ia.text(root, fonts, &text);
                    self.after_input(el, id, events);
                }
            }
            // the input method went (switched off, the window left) without ending it
            Ime::Disabled => {
                if ia.set_preedit(root, "", None) {
                    f.redraw();
                }
            }
            _ => {}
        }
    }

    /// Files dragged from another program over the window, dropped on it or taken away.
    #[cfg(not(windows))]
    fn drag_event(&mut self, el: &dyn ActiveEventLoop, id: FormId, event: WindowEvent) {
        let Some(f) = self.windows.get_mut(&id) else { return };
        match event {
            WindowEvent::DragEntered { id: transfer, position } => {
                let files = winit::data_transfer::TypeHint::UriList;
                let has_files = el.data_transfer(transfer).is_ok_and(|t| t.has_type(&files));
                if has_files
                    && el
                        .set_valid_dnd_actions(transfer, &[winit::event_loop::DndAction::Copy])
                        .is_ok()
                {
                    f.dragging = true;
                    f.drag_at = position;
                }
            }
            WindowEvent::DragPosition { position, .. } => f.drag_at = Some(position),
            WindowEvent::DragLeft { .. } => {
                f.drag_left |= std::mem::take(&mut f.dragging);
            }
            // the files come later (`DataTransferReceived`); passed on in about_to_wait
            WindowEvent::DragDropped { id: transfer, .. } if std::mem::take(&mut f.dragging) => {
                let files = winit::data_transfer::TypeHint::UriList;
                if el.fetch_data_transfer(transfer, &files).is_ok() {
                    f.drop_at = f.cursor_now();
                    f.fetching = Some(transfer);
                }
            }
            WindowEvent::DataTransferReceived { id: transfer, value, .. }
                if f.fetching == Some(transfer) =>
            {
                match value.try_as_uris() {
                    Ok(uris) => {
                        f.fetching = None;
                        f.dropped.extend(uris.iter().filter_map(|u| super::drops::file_path(u)));
                    }
                    // the rest of the data comes with the next event
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => f.fetching = None,
                }
            }
            _ => {}
        }
    }
}

/// Runs the program with `main` as its main form until that closes; returns its `DialogResult`
/// (`DialogResult::Cancel` if closed by the frame) and its controls.
///
/// `handler` gets every event of every form together with a `Context` that names the form
/// and can open dialogs (`show_modal`) and windows (`show`) and close forms. A closed form is
/// reported to its owner as `AppEvent::Closed`; closing the main form ends the program and
/// closes the others. `Flow::Close(r)` closes the form the event is about.
///
/// Every window's client area is its form's client size at its display's scale;
/// the form follows when the window is resized.
pub fn run_app<H>(
    main: Control,
    fonts: &Fonts,
    handler: H,
) -> Result<(DialogResult, Control), Error>
where
    H: FnMut(&mut Context, AppEvent) -> Flow,
{
    run_app_with_waker(main, fonts, |_| handler)
}

/// `run_app` for programs that do work in other threads: `make` gets a `Waker` for them before
/// the event loop starts and returns the handler. Each `Waker::wake` brings an
/// `AppEvent::Wake` to the handler.
pub fn run_app_with_waker<M, H>(
    main: Control,
    fonts: &Fonts,
    make: M,
) -> Result<(DialogResult, Control), Error>
where
    M: FnOnce(Waker) -> H,
    H: FnMut(&mut Context, AppEvent) -> Flow,
{
    let mut event_loop = EventLoop::new()?;
    let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut host = host_of(main, fonts, make, &event_loop, ended.clone());
    let main = host.main;
    #[cfg(windows)]
    {
        let proxy = event_loop.create_proxy();
        crate::ole_drop::set_waker(move || proxy.wake_up());
    }
    let run = run_on_demand(&mut event_loop, &mut host);
    ended.store(true, std::sync::atomic::Ordering::SeqCst);
    run?;
    if let Some(e) = host.error {
        return Err(e);
    }
    if let Some(r) = host.result {
        return Ok(r);
    }
    let i = host.forms.index(main).ok_or(Error::MainFormLost)?;
    Ok((DialogResult::Cancel, host.forms.slots.swap_remove(i).root))
}

/// `run_app_with_waker` in a page, which goes on when this returns: the program runs with the
/// page's events until the page is closed.
#[cfg(target_family = "wasm")]
pub fn run_in_page<M, H>(main: Control, fonts: &'static Fonts, make: M) -> Result<(), Error>
where
    M: FnOnce(Waker) -> H,
    H: FnMut(&mut Context, AppEvent) -> Flow + 'static,
{
    let event_loop = EventLoop::new()?;
    super::web::begin(event_loop.create_proxy());
    let host = host_of(main, fonts, make, &event_loop, std::sync::Arc::default());
    event_loop.run_app(Box::new(host))?;
    Ok(())
}

/// The host of a program with the main form `main` ([`run_app_with_waker`]).
fn host_of<'f, M, H>(
    main: Control,
    fonts: &'f Fonts,
    make: M,
    event_loop: &EventLoop,
    ended: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Host<'f, H>
where
    M: FnOnce(Waker) -> H,
    H: FnMut(&mut Context, AppEvent) -> Flow,
{
    let woken = Woken::default();
    let handler = make(Waker { proxy: event_loop.create_proxy(), woken: woken.clone(), ended });
    let mut forms = Forms::default();
    let main = forms.open(main, None, false);
    Host {
        fonts,
        startup: Startup::Preparing,
        handler,
        forms,
        windows: HashMap::new(),
        ids: HashMap::new(),
        main,
        result: None,
        error: None,
        focus_lost: false,
        active: true,
        appearance: None,
        #[cfg(not(target_family = "wasm"))]
        proxy: event_loop.create_proxy(),
        #[cfg(not(target_family = "wasm"))]
        asks: super::access::Asks::default(),
        woken,
    }
}

/// Whether the program as a whole lost the focus (`ApplicationDeactivate`): a window lost it in
/// this batch of events and none of the program's windows has it now. Focus moving to another
/// window of the program gives that one's `Focused(true)` in the same batch.
fn program_deactivated(focus_lost: bool, mut focused: impl Iterator<Item = bool>) -> bool {
    focus_lost && !focused.any(|f| f)
}

/// Whether the program is the active one after a batch of events: it `was`, and stays so until
/// it loses the focus to another program. That no window has the focus is not enough: a dialog
/// is gone before its owner hears that it has the focus, and macOS tells a new window nothing.
fn still_active(was: bool, deactivated: bool, focused: bool) -> bool {
    focused || (was && !deactivated)
}

/// The size in pixels to ask for when the scale of a window changes, `form` being its size in
/// points with the border; None for a maximized window: winit restores one that gets another
/// size than its own.
fn size_at_scale(maximized: bool, scale: Scale, form: (i32, i32)) -> Option<PhysicalSize<u32>> {
    (!maximized).then(|| scale.size(form.0 as u32, form.1 as u32).into())
}

#[cfg(test)]
mod scale_tests {
    use super::{PhysicalSize, Scale, size_at_scale};

    #[test]
    fn a_maximized_window_keeps_its_size_at_another_scale() {
        for (maximized, dpi, form, size) in [
            (false, 96, (400, 300), Some((400, 300))),
            (false, 144, (400, 300), Some((600, 450))),
            (false, 96, (1, 1), Some((1, 1))),
            (true, 96, (1280, 688), None),
            (true, 144, (1920, 1032), None),
        ] {
            let got = size_at_scale(maximized, Scale::from_dpi(dpi), form);
            assert_eq!(got, size.map(PhysicalSize::<u32>::from), "{maximized} {dpi} {form:?}");
        }
    }
}

#[cfg(test)]
mod focus_tests {
    use super::{program_deactivated, still_active};

    #[test]
    fn hints_go_only_when_the_program_loses_the_focus() {
        // the main window loses the focus to a dialog of the program: no deactivation
        assert!(!program_deactivated(true, [false, true].into_iter()));
        // to another program: deactivated
        assert!(program_deactivated(true, [false, false].into_iter()));
        // no window lost the focus in this batch
        assert!(!program_deactivated(false, [false, false].into_iter()));
        assert!(!program_deactivated(false, [true].into_iter()));
    }

    #[test]
    fn the_program_is_active_until_another_one_gets_the_focus() {
        // at the start and between the end of a dialog and the focus of its owner no window
        // has the focus
        assert!(still_active(true, false, false));
        // another program is in front, until a window gets the focus again
        assert!(!still_active(true, true, false));
        assert!(!still_active(false, false, false));
        assert!(still_active(false, false, true));
    }
}
