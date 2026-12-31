//! Input handling for a form: which control is under the mouse, pressed or focused, and what
//! mouse and keyboard do to controls (as on Windows).
//!
//! Positions are logical pixels (96 dpi) relative to the form's client area. The functions
//! return whether the form must be repainted, or the events controls report.
//!
//! Controls with their own input model (edits, memos, combo boxes, lists, consoles, menus) get
//! their input through the dispatch points (`dispatch`); what they do not handle
//! falls through to the dialog behaviour (Tab, Enter, Escape, arrows, access keys).

use crate::bitmap::Rect;
use crate::edit;
use crate::font::Fonts;
use crate::form::{Control, ControlId};
use crate::input::{Answer, Event, Key, Mods, MouseButton, Source};
use crate::lists;
use crate::menu::{MenuState, Menus};
use crate::scale::Scale;
use crate::widget::{Cursor, Kind};
use portable::time::{Duration, Instant};
use std::cell::RefCell;
use std::rc::Rc;

use dispatch::{
    auto_select, control_key, control_text, control_wheel, dropped_combo, edit_input,
    edit_input_with, forward_mouse, input_line, leave_all, repeats, updown_step,
};
use tree::{
    Accel, check_radio, console_hint, cycle, dialog_result, find_accel, find_shown, focus_list,
    has_edit_menu, has_model, id_at, is_button, is_clickable, is_edit, is_radio, is_tab_stop,
    list_cell_hint, node_mut, tab_at, tab_order, takes_text, toggle,
};

mod assist;
mod dispatch;
mod hints;
mod render;
#[cfg(test)]
mod tests;
mod tree;

pub use dispatch::dropdown_at;
pub use hints::{drop_path_at, drop_target_at, target_at};
pub use tree::{
    Hit, HitPolicy, find_path, hit, hit_test, is_shown, node, origin, path_of, shown, tab_stops,
    takes_focus,
};

/// Windows' default double-click time (`GetDoubleClickTime`) and size (`SM_CXDOUBLECLK`).
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_SIZE: i32 = 4;

/// How often a selection drag scrolls while the mouse is outside the text, and a held scroll
/// bar arrow or list selection repeats.
const DRAG_TICK: Duration = Duration::from_millis(50);

/// The clipboard (the system's unless replaced), shared by the clones of an `Interaction`.
#[derive(Clone)]
struct Clip(Rc<RefCell<Box<dyn edit::Clipboard>>>);

impl Default for Clip {
    fn default() -> Self {
        Clip(Rc::new(RefCell::new(Box::<edit::SystemClipboard>::default())))
    }
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Clip")
    }
}

/// A control in the tree: the indices of the children on the way from the form.
pub type Path = Vec<usize>;

/// Interaction state of one form.
#[derive(Debug, Default)]
pub struct Interaction {
    /// The focused control.
    pub(crate) focus: Option<ControlId>,
    /// The control under the mouse.
    pub(crate) hot: Option<ControlId>,
    /// The control that has the mouse captured (pressed with the left button).
    pub(crate) capture: Option<ControlId>,
    /// Keyboard cues: on from a Tab, arrow or Alt key to the next click; the focused control
    /// then shows its focus rectangle. (Windows keeps them until the window closes,
    /// `UISF_HIDEFOCUS`.)
    pub(crate) keyboard_cues: bool,
    /// The button, check box or radio button held down with Space.
    pub(crate) space: Option<ControlId>,
    /// The hint (tooltip) of the control or toolbar item under the mouse.
    pub(crate) hint: crate::hint::HintState,
    /// Menus and toolbars of the form.
    pub(crate) menus: MenuState,
    /// The caret is in its visible blink phase and the window is active (set by the host).
    pub(crate) caret_visible: bool,
    /// The scale the form is drawn at (set by the host): the tabs are where they are drawn.
    pub(crate) scale: Scale,
    clipboard: Clip,
    /// The edit or memo whose built-in context menu is open.
    edit_menu: Option<ControlId>,
    /// Where the last context menu was asked for (form coordinates).
    context_point: (i32, i32),
    /// The last left button down: when, where, and how many clicks in a row.
    last_down: Option<(Instant, i32, i32, u32)>,
    /// The last mouse position, for repeats while a button is held.
    mouse: (i32, i32),
    /// The left button is held on a list, console or drop-down list (repeats scrolling).
    repeating: bool,
    /// The arrow of an up-down control held down: up or not, since when, steps so far.
    updown: Option<(bool, Instant, u32)>,
    /// When a held button or a selection drag repeats next (`deadline` starts it, `tick` moves
    /// it on).
    repeat_due: Option<Instant>,
    /// The focus last reported by `focus_moved`.
    entered: Option<ControlId>,
    /// The program's hints over its consoles.
    pub(crate) console_hints: Option<crate::console::HintSource>,
}

/// Whether text is being selected with the mouse in an edit, memo or combo box's edit (held
/// outside, the selection scrolls on at every `DRAG_TICK`).
fn selecting_text(c: &Control) -> bool {
    match &c.kind {
        Kind::Edit(e) => e.state.dragging(),
        Kind::ComboBox(cb) => cb.edit.dragging(),
        _ => false,
    }
}

/// The state of the control's edit, if it has one: input line, edit, memo, combo box with one.
fn edit_state(k: &mut Kind) -> Option<&mut edit::EditState> {
    match k {
        Kind::InputLine(il) => Some(&mut il.state),
        Kind::Edit(e) => Some(&mut e.state),
        Kind::ComboBox(cb) if lists::is_editable(cb) => Some(&mut cb.edit),
        _ => None,
    }
}

/// The event `make` (`Event::MouseDown` / `MouseMove` / `MouseUp`) for a control that reports
/// mouse events.
fn mouse_event(
    root: &Control,
    path: &Path,
    make: fn(Source, i32, i32) -> Event,
    x: i32,
    y: i32,
) -> Option<Event> {
    let c = node(root, path).filter(|c| c.mouse_events)?;
    Some(make(Source::of(c), x, y))
}

/// Removes the drop carets of the input lines in `c` (at path `at`) except the one at `keep`;
/// whether there was one.
fn clear_drop_carets(c: &mut Control, keep: Option<&[usize]>, at: &mut Vec<usize>) -> bool {
    let mut cleared = false;
    if keep != Some(at.as_slice())
        && let Some(il) = c.input_line_mut()
    {
        cleared |= il.drag_leave();
    }
    for (i, ch) in c.children.iter_mut().enumerate() {
        at.push(i);
        cleared |= clear_drop_carets(ch, keep, at);
        at.pop();
    }
    cleared
}

/// What the mouse did, as the dispatch points get it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Down(MouseButton),
    Up(MouseButton),
    Move,
}

impl Interaction {
    /// Starts with the focus on the form's active control, else on the first tab stop.
    pub fn new(root: &mut Control) -> Self {
        let mut ia = Interaction::default();
        let active = root
            .window()
            .and_then(|w| w.active_control.as_deref())
            .and_then(|n| find_path(root, n))
            .filter(|p| is_shown(root, p));
        ia.focus =
            active.or_else(|| tab_stops(root).into_iter().next()).and_then(|p| id_at(root, &p));
        ia.sync(root);
        ia
    }

    /// Its events: `MouseMove` of a control with the mouse captured, a console's text dragged
    /// out, what a drag selects in a list.
    pub fn mouse_move(&mut self, root: &mut Control, fonts: &Fonts, x: i32, y: i32) -> Answer {
        self.mouse = (x, y);
        // the application's hint and a console's own one, side by side; over a console the
        // application's hint control is the console (with the hint text it inherits, if any)
        // the bars of the form are collected once, for the hint and for the menus
        let m = Menus::new(root, fonts);
        let (app, console) = if self.menus.is_active() || dropped_combo(root).is_some() {
            (None, None)
        } else {
            // a list view's cut-off cell shows its whole text
            let app = list_cell_hint(root, fonts, x, y).or_else(|| target_at(root, &m, x, y));
            let hints = self.console_hints.as_ref();
            (app, hints.and_then(|h| console_hint(root, fonts, &*h.0, x, y)))
        };
        let hint = self.hint.mouse_move(Instant::now(), app, console, x, y);
        let menu = if self.captured() {
            Answer { repaint: self.menus.mouse_leave(), ..Answer::default() }
        } else {
            self.menus.mouse_move(&m, x, y)
        };
        self.move_mouse(root, fonts, menu, x, y).and_repaint(hint)
    }

    /// Whether a control pressed with the left button has the mouse, so that the bars under it
    /// do not get it. Who gets the mouse, in this order: an open menu, the open list of a combo
    /// box, the control that captured it, the bars of menus and toolbars, the control under it.
    fn captured(&self) -> bool {
        self.capture.is_some() && !self.menus.is_active()
    }

    /// `menu`: what the menus made of the move.
    fn move_mouse(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        menu: Answer,
        x: i32,
        y: i32,
    ) -> Answer {
        let menu = self.menu_answer(root, fonts, menu);
        if menu.handled {
            return menu;
        }
        // (an item of a bar the mouse has just left is drawn anew as well)
        let menus = menu.repaint;
        let list = self.dropdown_mouse(root, fonts, MouseAction::Move, x, y);
        if list.handled {
            return list.and_repaint(menus);
        }
        let hit = hit_test(root, x, y);
        let capture = path_of(root, self.capture);
        let target = capture.clone().or_else(|| hit.clone());
        let hot = match &capture {
            Some(cap) => hit.filter(|h| h == cap),
            None => hit,
        };
        self.hot = hot.and_then(|p| id_at(root, &p));
        let dragged = capture.as_ref().and_then(|c| mouse_event(root, c, Event::MouseMove, x, y));
        let mut answer = target.map_or_else(Answer::default, |t| {
            forward_mouse(root, fonts, &t, MouseAction::Move, x, y, Mods::default(), 0)
        });
        answer.events.splice(0..0, dragged);
        let synced = self.sync(root);
        answer.and_repaint(menus | synced)
    }

    /// Text dropped at (`x`, `y`) (form coordinates) on the input line at `path`: inserted
    /// there as plain text and selected (a rich edit taking a drop). Its events.
    pub fn drop_text(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        path: &Path,
        x: i32,
        y: i32,
        text: &str,
    ) -> Vec<Event> {
        let (ox, oy) = origin(root, path);
        let Some(c) = node_mut(root, path) else { return Vec::new() };
        let answer = input_line(c, fonts, |il, m, r| il.drop_text(m, r, x - ox, y - oy, text));
        self.sync(root);
        answer.events
    }

    /// Text dragged over (`x`, `y`) (form coordinates): the drop caret of the input line at
    /// `path` goes to the char boundary there (`None`: over no input line); the other input
    /// lines lose theirs. Returns whether to repaint.
    pub fn drag_over_input(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        path: Option<&[usize]>,
        x: i32,
        y: i32,
    ) -> bool {
        let mut repaint = clear_drop_carets(root, path, &mut Vec::new());
        if let Some(path) = path {
            let (ox, oy) = origin(root, path);
            if let Some(c) = node_mut(root, path) {
                let face = c.face(fonts);
                let r = Rect::new(0, 0, c.rect.w, c.rect.h);
                if let Some(il) = c.input_line_mut() {
                    repaint |= il.drag_over(&face, r, x - ox, y - oy);
                }
            }
        }
        repaint
    }

    /// The drag has left the form or ended: no drop caret. Returns whether to repaint.
    pub fn drag_leave_inputs(&mut self, root: &mut Control) -> bool {
        clear_drop_carets(root, None, &mut Vec::new())
    }

    /// The press of the left button ends without its release (a drag out of the program took
    /// the mouse, as OLE takes the capture): no capture, no repeating.
    pub fn cancel_press(&mut self) {
        self.capture = None;
        self.repeating = false;
        self.repeat_due = None;
        self.updown = None;
    }

    /// The press ends as in [`cancel_press`](Self::cancel_press), its release going elsewhere:
    /// the control sees one here, or its scroll bar would follow the mouse afterwards without a
    /// button held; it does nothing for the program.
    fn release(&mut self, root: &mut Control, fonts: &Fonts) {
        if let Some(path) = path_of(root, self.capture) {
            let (x, y) = self.mouse;
            let up = MouseAction::Up(MouseButton::Left);
            let _ = forward_mouse(root, fonts, &path, up, x, y, Mods::default(), 0);
        }
        self.cancel_press();
    }

    /// Forgets the controls that are no longer in the tree (the program has removed controls):
    /// they lose the focus, the mouse or the capture. The host calls it after every call of the
    /// program. Controls that only moved in the tree keep them.
    pub fn validate(&mut self, root: &Control) {
        let dead = |id: &Option<ControlId>| id.is_some_and(|id| root.by_id(id).is_none());
        if dead(&self.capture) {
            self.capture = None;
            self.repeating = false;
            self.updown = None;
            self.repeat_due = None;
        }
        for p in [
            &mut self.focus,
            &mut self.hot,
            &mut self.space,
            &mut self.edit_menu,
            &mut self.entered,
        ] {
            if dead(p) {
                *p = None;
            }
        }
    }

    /// The mouse pointer of the control with the mouse captured, else of the one under the
    /// mouse; `None` for the default. While a menu or a combo box's list is open the arrow,
    /// also over the controls beneath (Windows' menu loop and the list's capture). The bars of a
    /// dock are controls of their own in Delphi, with the default pointer: the dock's pointer
    /// shows only beside them (the channel bar's dock, which moves the splitter). Over a web
    /// address in a console the hand, over the dividers of a list's columns the one for sizing
    /// them.
    pub fn cursor_at(&self, root: &Control, fonts: &Fonts, x: i32, y: i32) -> Option<Cursor> {
        if self.menus.is_active() || dropped_combo(root).is_some() {
            return Some(Cursor::Arrow);
        }
        if let Some(id) = self.capture {
            let c = root.by_id(id)?;
            let sizing =
                |s: &lists::ListViewState| matches!(s.header, Some(lists::HeaderDrag::Size { .. }));
            return if c.list().is_some_and(sizing) { Some(Cursor::HSplit) } else { c.cursor };
        }
        let path = hit_test(root, x, y)?;
        let c = node(root, &path)?;
        if let Kind::ListView(lv) = &c.kind {
            let (ox, oy) = origin(root, &path);
            let r = Rect::new(0, 0, c.rect.w, c.rect.h);
            let (face, assets) = (c.face(fonts), fonts.assets());
            let at = lists::ListViewAt { lv, r, face: &face, assets: &assets };
            if at.sizes_at(&lv.list, x - ox, y - oy) {
                return Some(Cursor::HSplit);
            }
        }
        if matches!(c.kind, Kind::Dock(_)) {
            let (ox, oy) = origin(root, &path);
            let face = crate::menu::menu_face(fonts);
            let bars = crate::menu::dock_bars(c, &face, &fonts.assets());
            if bars.iter().any(|b| b.rect().contains(x - ox, y - oy)) {
                return Some(Cursor::Arrow);
            }
        }
        if let Some(buf) = c.console() {
            let (ox, oy) = origin(root, &path);
            let view = c.console_view(fonts);
            if buf.link_at(&view, x - ox, y - oy).is_some() {
                return Some(Cursor::Hand);
            }
        }
        c.cursor
    }

    /// The mouse left the window.
    pub fn mouse_leave(&mut self, root: &mut Control) -> bool {
        self.hot = None;
        self.hint.leave() | self.menus.mouse_leave() | leave_all(root) | self.sync(root)
    }

    /// A modal window blocks this one: the captured mouse and a held Space are let go, a
    /// composition ends, menus and the list of a combo box close, and nothing stays under the
    /// mouse.
    pub fn blocked(&mut self, root: &mut Control, fonts: &Fonts) -> bool {
        // the release goes to the dialog, and so does what the input method says from now on
        self.release(root, fonts);
        self.set_preedit(root, "", None);
        self.space = None;
        if let Some(c) = dropped_combo(root).and_then(|p| node_mut(root, &p))
            && let Kind::ComboBox(cb) = &mut c.kind
        {
            lists::lend(cb, |cb, st| lists::drop_close(cb, st, false));
        }
        self.menus.close() | self.mouse_leave(root)
    }

    pub fn mouse_down(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        x: i32,
        y: i32,
        button: MouseButton,
        mods: Mods,
    ) -> Vec<Event> {
        self.mouse = (x, y);
        self.hint.input();
        if std::mem::take(&mut self.keyboard_cues) {
            self.sync(root);
        }
        let menu = self.menu_mouse(root, fonts, MouseAction::Down(button), x, y);
        if menu.handled {
            return menu.events;
        }
        let list = self.dropdown_mouse(root, fonts, MouseAction::Down(button), x, y);
        if list.handled {
            self.repeating = button == MouseButton::Left;
            return list.events;
        }
        let events = self.press(root, fonts, x, y, button, mods);
        self.fit_dropdown(root, fonts);
        events
    }

    /// A button pressed on a control.
    fn press(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        x: i32,
        y: i32,
        button: MouseButton,
        mods: Mods,
    ) -> Vec<Event> {
        let clicks = if button == MouseButton::Left { self.count_click(x, y) } else { 1 };
        let Some(path) = hit_test(root, x, y) else { return Vec::new() };
        self.hot = id_at(root, &path);
        let mut events = Vec::new();
        if button == MouseButton::Left {
            if let Some(page) = tab_at(root, fonts.at(self.scale), &path, x, y) {
                // comctl32 tabs switch on button down and take the focus
                events = self.select_page(root, &path, page);
                self.focus = id_at(root, &path);
                self.sync(root);
                return events;
            }
            if node(root, &path).is_some_and(|c| takes_focus(&c.kind)) {
                self.focus = id_at(root, &path);
            }
            self.capture = id_at(root, &path);
            self.repeating = node(root, &path).is_some_and(|c| repeats(&c.kind));
            events.extend(mouse_event(root, &path, Event::MouseDown, x, y));
            if node(root, &path).is_some_and(|c| matches!(c.kind, Kind::UpDown(_)))
                && is_shown(root, &path)
            {
                let up = y - origin(root, &path).1 < node(root, &path).map_or(0, |c| c.rect.h / 2);
                events.extend(updown_step(root, &path, up));
                self.updown = Some((up, Instant::now(), 1));
                self.repeating = true;
            }
        }
        let down = MouseAction::Down(button);
        events.extend(forward_mouse(root, fonts, &path, down, x, y, mods, clicks).events);
        if button == MouseButton::Right
            && let Some(c) = node(root, &path).filter(|c| c.mouse_events)
        {
            events.push(Event::RightMouseDown(Source::of(c), x, y));
        }
        self.sync(root);
        events
    }

    pub fn mouse_up(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        x: i32,
        y: i32,
        button: MouseButton,
        mods: Mods,
    ) -> Vec<Event> {
        self.mouse = (x, y);
        self.hint.input();
        if button == MouseButton::Left {
            self.repeating = false;
            self.updown = None;
            self.repeat_due = None;
        }
        // released over a bar, a press on a control still ends there
        let (up, held) = (MouseAction::Up(button), button == MouseButton::Left && self.captured());
        if !held {
            let menu = self.menu_mouse(root, fonts, up, x, y);
            if menu.handled {
                if button == MouseButton::Left {
                    self.release(root, fonts);
                }
                return menu.events;
            }
        }
        let list = self.dropdown_mouse(root, fonts, up, x, y);
        if list.handled {
            self.capture = None;
            return list.events;
        }
        let hit = hit_test(root, x, y);
        let captured = match button {
            MouseButton::Left => path_of(root, self.capture.take()),
            _ => None,
        };
        if let Some(cap) = captured.as_ref()
            && let Some(ev) = mouse_event(root, cap, Event::MouseUp, x, y)
        {
            // the model still sees the release (a scroll bar's pressed part ends), its own
            // events give way to the form's MouseUp
            forward_mouse(root, fonts, cap, up, x, y, mods, 0);
            self.hot = hit.and_then(|p| id_at(root, &p));
            self.sync(root);
            return vec![ev];
        }
        let mut events = match (captured, &hit) {
            (Some(cap), _) => {
                let answer = forward_mouse(root, fonts, &cap, up, x, y, mods, 0);
                match !answer.handled && hit.as_ref() == Some(&cap) {
                    true => self.click(root, &cap),
                    false => answer.events,
                }
            }
            (None, Some(p)) => forward_mouse(root, fonts, p, up, x, y, mods, 0).events,
            (None, None) => Vec::new(),
        };
        if button == MouseButton::Right {
            // WM_RBUTTONUP → WM_CONTEXTMENU at the mouse; the input line reported it itself
            self.context_point = (x, y);
            if let Some(p) =
                hit.clone().filter(|p| node(root, p).is_some_and(|c| c.input_line().is_none()))
            {
                events.extend(self.context_menu(root, fonts, p, Some((x, y))));
            }
        }
        self.hot = hit.and_then(|p| id_at(root, &p));
        self.sync(root);
        events
    }

    /// Mouse wheel; `lines` > 0 scrolls up. The wheel goes to the innermost control with a model under the mouse (as on
    /// Windows 10 and later); an open list of a combo box gets it wherever the mouse is, an open
    /// menu keeps it from the controls beneath.
    pub fn wheel(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        x: i32,
        y: i32,
        lines: i32,
    ) -> Answer {
        let hint = self.hint.input();
        let nothing = Answer { repaint: hint, ..Answer::default() };
        if self.menus.is_active() {
            return nothing;
        }
        if let Some(c) = dropped_combo(root).and_then(|p| node_mut(root, &p)) {
            return control_wheel(c, fonts, lines).and_repaint(hint);
        }
        let Some(mut path) = hit_test(root, x, y) else { return nothing };
        loop {
            if let Some(c) = node_mut(root, &path).filter(|c| has_model(&c.kind)) {
                return control_wheel(c, fonts, lines).and_repaint(hint);
            }
            if path.pop().is_none() {
                return nothing;
            }
        }
    }

    pub fn key_down(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        key: Key,
        mods: Mods,
    ) -> Vec<Event> {
        if matches!(key, Key::Tab | Key::Left | Key::Right | Key::Up | Key::Down) || mods.alt {
            self.keyboard_cues = true;
        }
        self.hint.key_down();
        let events = self.key(root, fonts, key, mods);
        self.sync(root);
        self.fit_dropdown(root, fonts);
        events
    }

    /// A key released: Space clicks the control it pressed (buttons click on release).
    pub fn key_up(&mut self, root: &mut Control, key: Key) -> Vec<Event> {
        self.hint.input();
        if key != Key::Space {
            return Vec::new();
        }
        let events = match self.space.take() {
            Some(id) if self.focus == Some(id) => match self.working_focus(root) {
                Some(p) => self.click(root, &p),
                None => Vec::new(),
            },
            _ => Vec::new(),
        };
        self.sync(root);
        events
    }

    /// Text typed (after keyboard layout and IME).
    pub fn text(&mut self, root: &mut Control, fonts: &Fonts, text: &str) -> Vec<Event> {
        self.hint.input();
        let menu = self.menu_text(root, fonts, text);
        let events = if menu.handled {
            menu.events
        } else if let Some(p) = self.typing_target(root) {
            self.focus = id_at(root, &p);
            node_mut(root, &p).map(|c| control_text(c, fonts, text).events).unwrap_or_default()
        } else if self.focus.and_then(|id| root.by_id(id)).is_some_and(|c| takes_text(&c.kind)) {
            // (a field disabled or hidden while it has the focus swallows what is typed)
            self.working_focus(root)
                .and_then(|p| node_mut(root, &p))
                .map(|c| control_text(c, fonts, text).events)
                .unwrap_or_default()
        } else {
            // In dialogs a plain letter works as an access key while the focus takes no text.
            text.chars()
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .find_map(|ch| self.dialog_char(root, fonts, ch))
                .unwrap_or_default()
        };
        self.sync(root);
        events
    }

    /// The focused control while it is shown and enabled. One the program has disabled or hidden
    /// keeps the focus (it may be enabled again at once), but keys and text do nothing there.
    fn working_focus(&self, root: &Control) -> Option<Path> {
        path_of(root, self.focus).filter(|p| is_shown(root, p))
    }

    /// The list of a combo box just opened learns how many items the window has room for.
    fn fit_dropdown(&mut self, root: &mut Control, fonts: &Fonts) {
        let Some(path) = dropped_combo(root) else { return };
        let rect = dropdown_at(root, fonts, &path);
        let Some(c) = node_mut(root, &path) else { return };
        let face = c.face(fonts);
        if let Kind::ComboBox(cb) = &mut c.kind {
            lists::lend(cb, |cb, st| lists::dropdown_fit(cb, st, rect, &face));
        }
    }

    /// Where typed text goes instead of the focused control: the shown, enabled input line of
    /// the form when the focus is on a console that hands its typing on
    /// ([`Console::typing_to_input`](crate::widget::Console::typing_to_input)).
    fn typing_target(&self, root: &Control) -> Option<Vec<usize>> {
        let focused = self.focus.and_then(|id| root.by_id(id))?;
        if !matches!(&focused.kind, Kind::Console(k) if k.typing_to_input) {
            return None;
        }
        find_shown(root, &|c| c.enabled && matches!(c.kind, Kind::InputLine(_)))
    }

    /// `Event::Exit` of the control the focus has left and `Event::Enter` of the one it has
    /// moved to since the last call.
    pub fn focus_moved(&mut self, root: &Control) -> Vec<Event> {
        if self.focus == self.entered {
            return Vec::new();
        }
        let left = std::mem::replace(&mut self.entered, self.focus);
        [
            left.and_then(|id| root.by_id(id)).map(|c| Event::Exit(Source::of(c))),
            self.entered.and_then(|id| root.by_id(id)).map(|c| Event::Enter(Source::of(c))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Moves the focus to the control `name`; false if it is not shown and enabled.
    pub fn set_focus(&mut self, root: &mut Control, name: &str) -> bool {
        let Some(p) = find_path(root, name).filter(|p| is_shown(root, p)) else { return false };
        auto_select(root, &p);
        self.focus = id_at(root, &p);
        self.sync(root);
        true
    }

    /// The host shows or hides the caret (blink phase, window active); returns whether to repaint.
    pub fn set_caret_visible(&mut self, root: &mut Control, on: bool) -> bool {
        self.caret_visible = on;
        self.sync(root)
    }

    /// When `tick` wants to run next: a submenu opening on hover, a selection drag scrolling,
    /// a held button repeating (every `DRAG_TICK` from `now` on, until `tick` has run it).
    pub fn deadline(&mut self, root: &Control, now: Instant) -> Option<Instant> {
        let drag = self.focus.and_then(|id| root.by_id(id)).is_some_and(selecting_text)
            || self
                .capture
                .and_then(|id| root.by_id(id))
                .and_then(|c| c.input_line())
                .is_some_and(|i| i.captured());
        let repeat = if drag || self.repeating {
            Some(*self.repeat_due.get_or_insert(now + DRAG_TICK))
        } else {
            self.repeat_due = None;
            None
        };
        [self.menus.deadline(), repeat, self.hint.deadline()].into_iter().flatten().min()
    }

    /// Runs timed work that is due. Its events: the steps of a held up-down arrow, what a drag
    /// that goes on selects in a list.
    pub fn tick(&mut self, root: &mut Control, fonts: &Fonts, now: Instant) -> Answer {
        // the bars are collected only when a submenu timer is due (else `tick` does nothing)
        let mut events = Vec::new();
        let mut repaint = self.menus.deadline().is_some_and(|due| due <= now)
            && self.menus.tick(&Menus::new(root, fonts), now);
        // drags and held buttons repeat when their time has come, not at every tick
        if self.repeat_due.is_some_and(|due| due <= now) {
            self.repeat_due = Some(now + DRAG_TICK);
            if let Some(id) = self.focus
                && let Some(c) = root.by_id_mut(id).filter(|c| selecting_text(c))
            {
                // a repaint only when the selection scrolled on (not while it cannot)
                if is_edit(&c.kind) {
                    repaint |= edit_input(c, fonts, |ed| ed.drag_tick()).repaint;
                } else {
                    let face = c.face(fonts);
                    let r = Rect::new(0, 0, c.rect.w, c.rect.h);
                    if let Kind::ComboBox(cb) = &mut c.kind {
                        repaint |= lists::combo_drag_tick(cb, r, &face).repaint;
                    }
                }
            }
            if self.repeating {
                let answer = self.repeat(root, fonts, now);
                repaint |= answer.repaint;
                events = answer.events;
            }
        }
        repaint |= self.hint.tick(
            now,
            &crate::hint::hint_face(fonts),
            Rect::new(0, 0, root.rect.w, root.rect.h),
        );
        repaint |= self.sync(root);
        Answer::done(repaint, events)
    }

    /// A held mouse button on a scroll bar arrow, a list or a console repeats its action.
    fn repeat(&mut self, root: &mut Control, fonts: &Fonts, now: Instant) -> Answer {
        let (x, y) = self.mouse;
        if let Some(path) = dropped_combo(root) {
            let rect = dropdown_at(root, fonts, &path);
            let Some(c) = node_mut(root, &path) else { return Answer::default() };
            let face = c.face(fonts);
            let Kind::ComboBox(cb) = &mut c.kind else { return Answer::default() };
            let out =
                lists::lend(cb, |cb, st| lists::dropdown_repeat(now, cb, st, rect, &face, x, y));
            return out.answer(Source::of(c));
        }
        let Some(path) = path_of(root, self.capture) else { return Answer::default() };
        if let Some((up, since, steps)) = self.updown {
            // comctl32: repeats after half a second, then about ten times a second
            let due = Duration::from_millis(500) + Duration::from_millis(100) * (steps - 1);
            if now.saturating_duration_since(since) < due
                || hit_test(root, x, y).as_ref() != Some(&path)
            {
                return Answer::default();
            }
            self.updown = Some((up, since, steps + 1));
            return Answer::used(true, updown_step(root, &path, up));
        }
        let (ox, oy) = origin(root, &path);
        let Some(c) = node_mut(root, &path) else { return Answer::default() };
        let (lx, ly) = (x - ox, y - oy);
        let face = c.face(fonts);
        let r = Rect::new(0, 0, c.rect.w, c.rect.h);
        let out = match &mut c.kind {
            Kind::ListBox(lb) => {
                let ui = &mut c.ui;
                lists::lend(lb, |lb, st| lists::listbox_repeat(now, lb, ui, st, r, &face, lx, ly))
            }
            Kind::ListView(lv) => {
                let assets = fonts.assets();
                lists::lend(lv, |lv, st| {
                    lists::ListViewAt { lv, r, face: &face, assets: &assets }
                        .repeat(now, st, lx, ly)
                })
            }
            Kind::Console(_) => {
                let view = crate::console::View::new(r, &face);
                let moved = c.console_mut().is_some_and(|b| b.repeat(now, &view, lx, ly));
                return Answer::done(moved, Vec::new());
            }
            Kind::InputLine(il) => return Answer::done(il.tick(now, &face, r), Vec::new()),
            Kind::Edit(e) if e.state.bars_captured() => {
                return edit_input_with(c, fonts, |ed, a| {
                    let repaint = ed.bars_repeat(now, a, lx, ly);
                    edit::Response { handled: true, repaint, ..Default::default() }
                });
            }
            _ => return Answer::default(),
        };
        out.answer(Source::of(c))
    }

    /// While a combo box's list is dropped down it gets all mouse input (in form coordinates):
    /// a click outside closes it and goes nowhere else, except on the combo box itself.
    fn dropdown_mouse(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        action: MouseAction,
        x: i32,
        y: i32,
    ) -> Answer {
        let Some(path) = dropped_combo(root) else { return Answer::default() };
        let rect = dropdown_at(root, fonts, &path);
        let (ox, oy) = origin(root, &path);
        let Some(c) = node_mut(root, &path) else { return Answer::default() };
        let face = c.face(fonts);
        let on_combo = Rect::new(ox, oy, c.rect.w, c.rect.h).contains(x, y);
        let Kind::ComboBox(cb) = &mut c.kind else { return Answer::default() };
        let r = match action {
            MouseAction::Move => {
                lists::lend(cb, |cb, st| lists::dropdown_mouse_move(cb, st, rect, &face, x, y))
            }
            MouseAction::Down(b) if on_combo => {
                lists::lend(cb, |cb, st| lists::combo_mouse_down(cb, st, b))
            }
            MouseAction::Down(_) => {
                lists::lend(cb, |cb, st| lists::dropdown_mouse_down(cb, st, rect, &face, x, y))
            }
            MouseAction::Up(b) => {
                lists::lend(cb, |cb, st| lists::dropdown_mouse_up(cb, st, rect, &face, x, y, b))
            }
        };
        let answer = r.answer(Source::of(c));
        let synced = self.sync(root);
        Answer { handled: true, ..answer.and_repaint(synced) }
    }

    /// Alt pressed and released alone: enters or leaves menu mode.
    pub fn alt_tap(&mut self, root: &mut Control, fonts: &Fonts) -> bool {
        self.keyboard_cues = true;
        let hint = self.hint.input();
        let o = self.menus.alt_tap(&Menus::new(root, fonts));
        hint | o.repaint | self.sync(root)
    }

    /// The program lost the focus: open menus close and menu mode ends, as on Windows.
    /// Returns whether to repaint.
    pub fn close_menus(&mut self, root: &mut Control) -> bool {
        self.menus.close() | self.sync(root)
    }

    /// Alt held or released: menus underline their access keys while it is held.
    pub fn set_alt_held(&mut self, root: &mut Control, held: bool) -> bool {
        self.menus.set_alt_held(held) | self.sync(root)
    }

    /// Counts a left button down as single, double or triple click (Windows' rules).
    fn count_click(&mut self, x: i32, y: i32) -> u32 {
        let now = Instant::now();
        let clicks = match self.last_down {
            Some((t, px, py, n))
                if now - t <= DOUBLE_CLICK
                    && (x - px).abs() <= DOUBLE_CLICK_SIZE / 2
                    && (y - py).abs() <= DOUBLE_CLICK_SIZE / 2 =>
            {
                n + 1
            }
            _ => 1,
        };
        self.last_down = Some((now, x, y, clicks));
        clicks
    }

    /// Menus get the mouse before the controls.
    fn menu_mouse(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        action: MouseAction,
        x: i32,
        y: i32,
    ) -> Answer {
        let m = Menus::new(root, fonts);
        let o = match action {
            // `mouse_move` gives the menus the move itself
            MouseAction::Move => return Answer::default(),
            MouseAction::Down(b) => self.menus.mouse_down(&m, x, y, b),
            MouseAction::Up(b) => self.menus.mouse_up(&m, x, y, b),
        };
        self.menu_answer(root, fonts, o)
    }

    /// Menus get keys before the focused control: an open menu takes all keys; F10, Alt+letter
    /// of a menu bar item and shortcuts open or run items.
    fn menu_key(&mut self, root: &mut Control, fonts: &Fonts, key: Key, mods: Mods) -> Answer {
        let o = self.menus.key_down(&Menus::new(root, fonts), key, mods);
        self.menu_answer(root, fonts, o)
    }

    /// Typed text while a menu is open (access keys of its items).
    fn menu_text(&mut self, root: &mut Control, fonts: &Fonts, text: &str) -> Answer {
        // outside menu mode text is not the menus' (no need to collect the bars)
        let o = match self.menus.is_active() {
            true => self.menus.text(&Menus::new(root, fonts), text),
            false => Answer::default(),
        };
        self.menu_answer(root, fonts, o)
    }

    /// When the built-in edit menu has closed, its chosen entry runs on its edit instead of
    /// being reported.
    fn menu_answer(&mut self, root: &mut Control, fonts: &Fonts, mut o: Answer) -> Answer {
        if self.edit_menu.is_some() && !self.menus.is_active() {
            let path = path_of(root, self.edit_menu.take()).unwrap_or_default();
            let mut events = Vec::new();
            for e in std::mem::take(&mut o.events) {
                match &e {
                    Event::Click(n) if edit::MenuCommand::from_name(n).is_some() => {
                        let cmd = edit::MenuCommand::from_name(n).unwrap();
                        events.extend(self.edit_command(root, fonts, &path, cmd));
                    }
                    _ => events.push(e),
                }
            }
            o.events = events;
        }
        let synced = self.sync(root);
        o.and_repaint(synced)
    }

    /// Runs an entry of the built-in context menu on the edit or memo at `path`.
    fn edit_command(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        path: &[usize],
        cmd: edit::MenuCommand,
    ) -> Vec<Event> {
        let clip = self.clipboard.clone();
        let Some(c) = node_mut(root, path).filter(|c| is_edit(&c.kind)) else {
            return Vec::new();
        };
        edit_input(c, fonts, |ed| ed.command(cmd, &mut **clip.0.borrow_mut())).events
    }

    /// Runs an edit command (Cut, Copy, Paste, Delete, Select All) on the input line `name`
    /// with the program's clipboard, as Paxon's Edit actions do for the channel's input line.
    /// On a console only Copy does something: its selected text goes to the clipboard.
    pub fn input_command(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        name: &str,
        cmd: edit::MenuCommand,
    ) -> Vec<Event> {
        use edit::MenuCommand as M;
        let clip = self.clipboard.clone();
        let Some(c) = find_path(root, name).and_then(|p| node_mut(root, &p)) else {
            return Vec::new();
        };
        if let Some(buf) = c.console() {
            if cmd == M::Copy {
                buf.copy(&mut **clip.0.borrow_mut());
            }
            return Vec::new();
        }
        let answer = input_line(c, fonts, |il, m, r| {
            let clip = &mut **clip.0.borrow_mut();
            match cmd {
                M::Cut => il.cut(m, r, clip),
                M::Copy => il.copy(m, r, clip),
                M::Paste => il.paste(m, r, clip),
                M::Delete => il.delete(m, r, clip),
                M::SelectAll => il.select_all(m, r),
                M::Undo => Default::default(),
            }
        });
        self.sync(root);
        answer.events
    }

    /// Replaces the selection of the input line `name` with `text`.
    pub fn input_insert(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        name: &str,
        text: &str,
    ) -> Vec<Event> {
        let Some(c) = find_path(root, name).and_then(|p| node_mut(root, &p)) else {
            return Vec::new();
        };
        let answer = input_line(c, fonts, |il, m, r| il.insert(m, r, text));
        self.sync(root);
        answer.events
    }

    /// The caret of the input line `name` at the end of its text, scrolled into view.
    pub fn input_caret_to_end(&mut self, root: &mut Control, fonts: &Fonts, name: &str) {
        let Some(c) = find_path(root, name).and_then(|p| node_mut(root, &p)) else { return };
        input_line(c, fonts, |il, m, r| il.caret_to_end(m, r));
        self.sync(root);
    }

    /// `WM_CONTEXTMENU` for the control at `path`, at `at` (form coordinates) or, from the
    /// keyboard (`None`), at the control: the input line reports `Event::ContextPopup`; else the
    /// first control from `path` up to the form with a `popup_menu` shows it (at its top left
    /// corner from the keyboard); an edit or memo without one shows the Windows edit menu (in
    /// its centre from the keyboard) and takes the focus.
    fn context_menu(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        path: Path,
        at: Option<(i32, i32)>,
    ) -> Vec<Event> {
        if self.menus.is_active() {
            return Vec::new();
        }
        self.hint.input();
        let keyboard = at.is_none();
        let mut p = path.clone();
        loop {
            let Some(c) = node(root, &p) else { return Vec::new() };
            let (ox, oy) = origin(root, &p);
            if p == path && c.input_line().is_some() {
                if keyboard {
                    self.context_point = (ox, oy);
                    return vec![Event::ContextPopup(Source::of(c))];
                }
                return Vec::new();
            }
            // a console: its program builds the menu
            if p == path && c.console().is_some() {
                self.context_point = at.unwrap_or((ox, oy));
                return vec![Event::ContextPopup(Source::of(c))];
            }
            if let Some(name) = c.popup_menu.clone() {
                let (x, y) = at.unwrap_or((ox, oy));
                self.context_point = (x, y);
                let m = Menus::new(root, fonts);
                if let Some(obj) = m.popup_menu(&name) {
                    self.menus.popup_object(&m, obj.clone(), x, y, keyboard);
                }
                self.sync(root);
                return Vec::new();
            }
            if p == path && has_edit_menu(&c.kind) {
                let (x, y) = at.unwrap_or((ox + c.rect.w / 2, oy + c.rect.h / 2));
                self.context_point = (x, y);
                let Kind::Edit(e) = &c.kind else { return Vec::new() };
                // not on a memo's scroll bars
                let r = Rect::new(0, 0, c.rect.w, c.rect.h);
                if at.is_some() && edit::Areas::of(r, e, &c.face(fonts)).on_bars(x - ox, y - oy) {
                    return Vec::new();
                }
                let opts = edit::Options::of(e);
                let can_paste = self.clipboard.0.borrow_mut().has_text();
                let menu = edit::context_menu(&e.text, &e.state, &opts, can_paste);
                let m = Menus::new(root, fonts);
                if self.menus.popup_object(&m, menu, x, y, keyboard) {
                    self.edit_menu = id_at(root, &path);
                    self.focus = self.edit_menu;
                }
                self.sync(root);
                return Vec::new();
            }
            if p.pop().is_none() {
                return Vec::new();
            }
        }
    }

    /// Opens the menu of the menu bar item `name` as the keys do (F10 and the arrow keys): its
    /// first entry selected; a shortcut of the program's for one menu. False if the item is
    /// hidden or has no menu to show.
    pub fn open_bar_menu(&mut self, root: &mut Control, fonts: &Fonts, name: &str) -> bool {
        self.hint.input();
        let ok = self.menus.open_menu_by_keyboard(&Menus::new(root, fonts), name);
        self.sync(root);
        ok
    }

    /// Opens the context menu `name` of the form (one that a control owns, see
    /// `menu::Menus::popup_menu`) at (`x`, `y`) in form coordinates; e.g. in answer to
    /// `Event::ContextPopup` at `context_point`. Its chosen item comes as `Event::Click`.
    /// False if there is no such menu, it has no visible items or a menu is open.
    pub fn popup(&mut self, root: &mut Control, fonts: &Fonts, name: &str, x: i32, y: i32) -> bool {
        self.hint.input();
        let ok = self.menus.popup(&Menus::new(root, fonts), name, x, y);
        self.sync(root);
        ok
    }

    /// Opens the context menu `name` below the control `below`, as [`Interaction::popup`].
    pub fn popup_below(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        name: &str,
        below: &str,
    ) -> bool {
        let Some(path) = find_path(root, below) else { return false };
        let (x, y) = origin(root, &path);
        let h = node(root, &path).map_or(0, |c| c.rect.h);
        self.popup(root, fonts, name, x, y + h)
    }

    /// Opens a context menu the program built, as Paxon's channel does for its console and
    /// input line.
    pub fn popup_menu(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        menu: crate::widget::PopupMenu,
        x: i32,
        y: i32,
    ) -> bool {
        self.hint.input();
        let ok = self.menus.popup_object(&Menus::new(root, fonts), menu, x, y, false);
        self.sync(root);
        ok
    }

    /// Where the last context menu was asked for, in form coordinates: the mouse position of
    /// the right button's release, or the control's top left corner when asked for with
    /// Shift+F10 or the menu key.
    pub fn context_point(&self) -> (i32, i32) {
        self.context_point
    }

    /// Puts `text` on the clipboard (a Copy button).
    pub fn copy_text(&self, text: &str) {
        self.clipboard.0.borrow_mut().set(text);
    }

    /// Replaces the clipboard (tests, or a program-wide one).
    pub fn set_clipboard(&mut self, clip: impl edit::Clipboard + 'static) {
        self.clipboard = Clip(Rc::new(RefCell::new(Box::new(clip))));
    }

    /// The IME composition string changed (`Ime::Preedit`): shown at the caret of the focused
    /// edit, memo, combo box or input line, not part of its text; `cursor` in chars of `text`.
    /// An empty text ends it. Returns whether to repaint.
    pub fn set_preedit(&mut self, root: &mut Control, text: &str, cursor: Option<usize>) -> bool {
        let pre = (!text.is_empty()).then(|| edit::Preedit { text: text.to_string(), cursor });
        let Some(c) = self.focus.and_then(|id| root.by_id_mut(id)) else { return false };
        let Some(state) = edit_state(&mut c.kind) else { return false };
        std::mem::replace(&mut state.preedit, pre.clone()) != pre
    }

    /// The caret of the focused edit, memo, combo box or input line in form coordinates (where
    /// the IME shows its candidate window).
    pub fn caret_rect(&self, root: &Control, fonts: &Fonts) -> Option<Rect> {
        let path = path_of(root, self.focus)?;
        let c = node(root, &path)?;
        let (ox, oy) = origin(root, &path);
        let face = c.face(fonts);
        let r = if let Some(il) = c.input_line() {
            il.caret_rect(&face, Rect::new(0, 0, c.rect.w, c.rect.h))
        } else if let Kind::Edit(e) = &c.kind {
            let opts = edit::Options::of(e);
            let area = edit::Areas::of(Rect::new(0, 0, c.rect.w, c.rect.h), e, &face).area;
            edit::caret_rect(&e.text, &e.state, &opts, &face, area)
        } else if let Kind::ComboBox(cb) = &c.kind
            && lists::is_editable(cb)
        {
            lists::combo_caret_rect(cb, Rect::new(0, 0, c.rect.w, c.rect.h), &face)
        } else {
            return None;
        };
        Some(r.offset(ox, oy))
    }

    /// The focused control.
    pub fn focus(&self) -> Option<ControlId> {
        self.focus
    }

    /// Puts the focus on `id` as it is, without `Enter`, auto-selection or syncing the
    /// controls (tests that walk the tab order from every stop).
    pub fn put_focus(&mut self, id: Option<ControlId>) {
        self.focus = id;
    }

    /// The control that has the mouse captured.
    pub fn capture(&self) -> Option<ControlId> {
        self.capture
    }

    /// Keyboard cues are on (focus rectangles shown).
    pub fn keyboard_cues(&self) -> bool {
        self.keyboard_cues
    }

    /// The menus and toolbars of the form.
    pub fn menus(&self) -> &MenuState {
        &self.menus
    }

    /// The menus and toolbars of the form, for their timers ([`MenuState::tick`]).
    pub fn menus_mut(&mut self) -> &mut MenuState {
        &mut self.menus
    }

    /// The form `root` drawn with its open menus and its hint.
    pub fn render<'f>(
        &self,
        root: &Control,
        fonts: impl Into<crate::font::ScaledFonts<'f>>,
    ) -> crate::bitmap::Bitmap {
        root.render_with(fonts, &self.menus, &self.hint)
    }

    /// As [`Interaction::render`], into `bmp` in its memory (a window's frame).
    pub fn render_into<'f>(
        &self,
        root: &Control,
        fonts: impl Into<crate::font::ScaledFonts<'f>>,
        bmp: &mut crate::bitmap::Bitmap,
    ) {
        root.render_with_into(fonts, &self.menus, &self.hint, bmp);
    }

    /// Draws only the caret of the focused control anew in `bmp`, the form as it was drawn last
    /// ([`Interaction::render_into`]): the caret blinks, nothing else has changed. The part of
    /// the form drawn; None if that takes a whole frame.
    pub(crate) fn render_caret(
        &self,
        root: &Control,
        fonts: crate::font::ScaledFonts<'_>,
        bmp: &mut crate::bitmap::Bitmap,
    ) -> Option<Rect> {
        if self.menus.is_active()
            || dropped_combo(root).is_some()
            || !self.hint.visible().is_empty()
        {
            return None;
        }
        // the whole line in the control
        let caret = self.caret_rect(root, fonts.logical())?;
        let path = path_of(root, self.focus)?;
        let line = Rect::new(origin(root, &path).0, caret.y - 3, caret.w, caret.h + 6);
        let part = Rect { w: node(root, &path)?.rect.w, ..line };
        root.render_part(fonts, part, bmp).then_some(part)
    }

    /// The name of the focused control.
    pub fn focused_name<'a>(&self, root: &'a Control) -> Option<&'a str> {
        self.focus.and_then(|id| root.by_id(id)).map(|c| c.name.as_str())
    }

    fn key(&mut self, root: &mut Control, fonts: &Fonts, key: Key, mods: Mods) -> Vec<Event> {
        let menu = self.menu_key(root, fonts, key, mods);
        if menu.handled {
            return menu.events;
        }
        // Escape while a row of a list is dragged: it stays where it was, and the dialog open
        if key == Key::Escape
            && let Some(Kind::ListView(lv)) =
                self.capture.and_then(|id| root.by_id_mut(id)).map(|c| &mut c.kind)
            && matches!(lv.list.row_drag, Some(lists::RowDrag::Move { .. }))
        {
            lv.list.row_drag = None;
            self.cancel_press();
            return Vec::new();
        }
        if key == Key::Apps || (key == Key::F(10) && mods.shift && !mods.ctrl && !mods.alt) {
            let path = path_of(root, self.focus).unwrap_or_default();
            return self.context_menu(root, fonts, path, None);
        }
        // UDS_ARROWKEYS: Up and Down in the buddy of an up-down control step its number
        let focus = self.working_focus(root);
        if matches!(key, Key::Up | Key::Down)
            && mods == Mods::default()
            && let Some(buddy) = focus.as_ref().and_then(|p| node(root, p))
            && let Some(ud) = find_shown(root, &|c| {
                matches!(&c.kind, Kind::UpDown(u)
                    if u.buddy.as_deref().is_some_and(|a| a == buddy.name))
            })
            && is_shown(root, &ud)
        {
            return updown_step(root, &ud, key == Key::Up);
        }
        if let Some(c) =
            focus.as_ref().and_then(|p| node_mut(root, p)).filter(|c| has_model(&c.kind))
        {
            let clip = self.clipboard.clone();
            let answer = control_key(c, fonts, key, mods, &mut **clip.0.borrow_mut());
            if answer.handled {
                return answer.events;
            }
        }
        match key {
            Key::Tab if mods.ctrl => self.next_page(root, !mods.shift),
            Key::Tab => self.tab(root, mods.shift),
            Key::Enter => {
                match self.focus.and_then(|id| root.by_id(id)).is_some_and(|c| is_button(&c.kind)) {
                    // (a button disabled by its click does not hand a second Enter to the
                    // default button)
                    true => focus.map_or_else(Vec::new, |p| self.click(root, &p)),
                    false => self.dialog_button(root, false),
                }
            }
            Key::Escape => self.dialog_button(root, true),
            Key::Space => {
                if focus.and_then(|p| node(root, &p)).is_some_and(|c| is_clickable(&c.kind)) {
                    self.space = self.focus;
                }
                Vec::new()
            }
            Key::Left | Key::Up => self.arrow(root, false),
            Key::Right | Key::Down => self.arrow(root, true),
            Key::Char(ch) if mods.alt && !mods.ctrl => {
                self.dialog_char(root, fonts, ch).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// Clicks a button, check box or radio button as the mouse or Space does.
    fn click(&mut self, root: &mut Control, path: &[usize]) -> Vec<Event> {
        let Some(c) = node_mut(root, path) else { return Vec::new() };
        let name = Source::of(c);
        match &c.kind {
            k if is_button(k) => {
                // the click first, then the button's dialog result
                let mut events = vec![Event::Click(name)];
                if let Some(r) = dialog_result(c) {
                    events.push(Event::Close(r));
                }
                events
            }
            Kind::CheckBox(_) => {
                toggle(c);
                vec![Event::Click(name.clone()), Event::Change(name)]
            }
            Kind::RadioButton(_) => check_radio(root, path),
            // a clickable label (the links of the settings pages)
            Kind::Label(l) if l.clickable => vec![Event::Click(name)],
            Kind::Image(i) if i.clickable => vec![Event::Click(name)],
            _ => Vec::new(),
        }
    }

    /// The focus moved by the keyboard; a radio button that gets it is checked (the button
    /// control sends `BN_CLICKED` on `WM_SETFOCUS`).
    fn focus_by_key(&mut self, root: &mut Control, path: Path) -> Vec<Event> {
        let radio = node(root, &path).is_some_and(|c| is_radio(&c.kind));
        auto_select(root, &path);
        self.focus = id_at(root, &path);
        if radio { check_radio(root, &path) } else { Vec::new() }
    }

    /// Tab and Shift+Tab: the next tab stop in tab order, wrapping around.
    fn tab(&mut self, root: &mut Control, back: bool) -> Vec<Event> {
        let all = focus_list(root);
        let focus = path_of(root, self.focus);
        let from = focus.and_then(|f| all.iter().position(|p| *p == f));
        match cycle(all.len(), from, back).find(|&i| is_tab_stop(root, &all[i])) {
            Some(i) if Some(i) != from => self.focus_by_key(root, all[i].clone()),
            _ => Vec::new(),
        }
    }

    /// Arrow keys: on a tab control they switch pages; on a button, check box or radio button
    /// they move the focus among the focusable siblings, wrapping around (tab stops or
    /// not).
    fn arrow(&mut self, root: &mut Control, forward: bool) -> Vec<Event> {
        let Some(f) = path_of(root, self.focus).filter(|f| !f.is_empty()) else {
            return Vec::new();
        };
        let Some(c) = node(root, &f) else { return Vec::new() };
        if matches!(c.kind, Kind::Tabs(_)) {
            let (pages, active) = c.tab_pages();
            let next = if forward { active + 1 } else { active.wrapping_sub(1) };
            return match pages.get(next) {
                Some(&page) => self.select_page(root, &f, page),
                None => Vec::new(),
            };
        }
        if !is_clickable(&c.kind) {
            return Vec::new();
        }
        let (parent_path, me) = f.split_at(f.len() - 1);
        let Some(parent) = node(root, parent_path) else { return Vec::new() };
        let siblings: Vec<usize> = tab_order(parent)
            .into_iter()
            .filter(|&i| parent.children[i].enabled && takes_focus(&parent.children[i].kind))
            .collect();
        let from = siblings.iter().position(|&i| i == me[0]);
        match cycle(siblings.len(), from, !forward).next().map(|i| siblings[i]) {
            Some(i) if i != me[0] => {
                let mut p = parent_path.to_vec();
                p.push(i);
                self.focus_by_key(root, p)
            }
            _ => Vec::new(),
        }
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab: the next page of the outermost tab control that holds the
    /// focus (else of the first tab control with tabs), wrapping around. Outermost, as in
    /// Windows: a page with a tab control of its own must not catch the keys; its pages
    /// change with the arrow keys on its tabs.
    fn next_page(&mut self, root: &mut Control, forward: bool) -> Vec<Event> {
        let has_tabs = |c: &Control| matches!(&c.kind, Kind::Tabs(t) if !t.hidden);
        let around_focus = path_of(root, self.focus).and_then(|f| {
            (0..=f.len()).map(|n| f[..n].to_vec()).find(|p| node(root, p).is_some_and(has_tabs))
        });
        let Some(pc) = around_focus.or_else(|| find_shown(root, &has_tabs)) else {
            return Vec::new();
        };
        let Some(c) = node(root, &pc) else { return Vec::new() };
        let (pages, active) = c.tab_pages();
        match cycle(pages.len(), Some(active), !forward).next() {
            Some(i) => self.select_page(root, &pc, pages[i]),
            None => Vec::new(),
        }
    }

    /// Shows page `page` (child index) of the tab control at `pc`. A focus on the old page
    /// moves to the first tab stop of the new one.
    fn select_page(&mut self, root: &mut Control, pc: &[usize], page: usize) -> Vec<Event> {
        let Some(c) = node_mut(root, pc) else { return Vec::new() };
        let old = c.active_page();
        if old == Some(page) || page >= c.children.len() {
            return Vec::new();
        }
        let name = c.children[page].name.clone();
        c.set_active_page(&name);
        let pc_name = Source::of(c);
        let on_old = |id: Option<ControlId>| {
            path_of(root, id).is_some_and(|p| {
                p.len() > pc.len() && p.starts_with(pc) && Some(p[pc.len()]) == old
            })
        };
        let (hot_on_old, focus_on_old) = (on_old(self.hot), on_old(self.focus));
        if hot_on_old {
            self.hot = None;
        }
        if focus_on_old {
            let first =
                tab_stops(root).into_iter().find(|p| p.len() > pc.len() && p.starts_with(pc));
            self.focus = id_at(root, &first.unwrap_or_else(|| pc.to_vec()));
        }
        vec![Event::Change(pc_name)]
    }

    /// Enter and Escape: clicks the first enabled, shown default or cancel button.
    fn dialog_button(&mut self, root: &mut Control, cancel: bool) -> Vec<Event> {
        let button = focus_list(root).into_iter().find(|p| {
            node(root, p).is_some_and(
                |c| matches!(&c.kind, Kind::Button(b) if if cancel { b.cancel } else { b.default }),
            )
        });
        match button {
            Some(p) => self.click(root, &p),
            None => Vec::new(),
        }
    }

    /// An access key; `None` if no control has it.
    fn dialog_char(&mut self, root: &mut Control, fonts: &Fonts, ch: char) -> Option<Vec<Event>> {
        let target = find_accel(root, root, fonts, &mut Vec::new(), ch)?;
        Some(match target {
            Accel::Click(p) => self.click(root, &p),
            Accel::Toggle(p) => {
                self.focus = id_at(root, &p);
                self.click(root, &p)
            }
            Accel::Focus(p) => self.focus_by_key(root, p),
            Accel::First(p) => {
                match tab_stops(root).into_iter().find(|s| s.len() > p.len() && s.starts_with(&p)) {
                    Some(s) => self.focus_by_key(root, s),
                    None => Vec::new(),
                }
            }
            Accel::Page(pc, page) => self.select_page(root, &pc, page),
        })
    }

    /// Writes hot, pressed, focused, cues and the default look into the controls' `ui`;
    /// returns whether anything changed.
    fn sync(&self, root: &mut Control) -> bool {
        let focus_button =
            self.focus.and_then(|id| root.by_id(id)).is_some_and(|c| is_button(&c.kind));
        self.sync_node(root, focus_button)
    }

    fn sync_node(&self, c: &mut Control, focus_button: bool) -> bool {
        let is = |id: Option<ControlId>| id == Some(c.id());
        let (focused, hot, captured, space) =
            (is(self.focus), is(self.hot) && c.enabled, is(self.capture), is(self.space));
        let mut ui = c.ui;
        ui.hot = hot;
        ui.focused = focused;
        ui.cues = focused && self.keyboard_cues;
        ui.caret_on = focused && self.caret_visible && c.enabled;
        if !focused
            && let Kind::ComboBox(cb) = &mut c.kind
            && cb.dropped
        {
            lists::lend(cb, |cb, st| lists::drop_close(cb, st, false));
        }
        // an IME composition belongs to the focused control
        let mut changed = false;
        if !focused && let Some(state) = edit_state(&mut c.kind) {
            changed |= state.preedit.take().is_some();
        }
        if let Kind::Dock(bars) = &mut c.kind {
            for b in bars {
                let look = Some(self.menus.bar_look(&b.name));
                if b.look != look {
                    b.look = look;
                    changed = true;
                }
            }
        }
        if !has_model(&c.kind) {
            ui.pressed = c.enabled && ((captured && hot) || (space && focused));
        }
        // a focused button looks like the default one, the others not
        ui.default = (focus_button && is_button(&c.kind)).then_some(focused);
        changed |= ui != c.ui;
        c.ui = ui;
        for child in &mut c.children {
            changed |= self.sync_node(child, focus_button);
        }
        changed
    }
}
