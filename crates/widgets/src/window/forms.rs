//! The open forms without their windows: opening, modality (which form takes input), closing
//! (owned forms first), the `Context` the program's handler gets, and `Harness`, which runs
//! forms without windows for tests.

use crate::bitmap::Rect;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::Event;
use crate::interact::Interaction;
use crate::widget::{self, DialogResult};
use std::collections::{HashMap, VecDeque};

use super::host::FormWindow;
use super::paint::paint_form;
use super::{AppEvent, Appearance, Flash, Flow, FormId, closes};

/// An open form: its controls, their input state, and who opened it.
pub(super) struct Slot {
    pub(super) id: FormId,
    pub(super) root: Control,
    pub(super) interaction: Interaction,
    pub(super) owner: Option<FormId>,
    pub(super) modal: bool,
    /// The controls may have changed since the form was drawn last ([`Forms::get_mut`]).
    pub(super) changed: bool,
}

/// A form removed by `Forms::remove`.
pub(super) struct Closed {
    pub(super) id: FormId,
    pub(super) owner: Option<FormId>,
    pub(super) result: DialogResult,
    pub(super) root: Control,
}

impl Closed {
    /// The report of the close to the owner, if the owner is still open: the owner and
    /// `AppEvent::Closed`.
    pub(super) fn report(self, forms: &Forms) -> Option<(FormId, AppEvent)> {
        let owner = self.owner.filter(|&o| forms.get(o).is_some())?;
        Some((
            owner,
            AppEvent::Closed { form: self.id, result: self.result, root: Box::new(self.root) },
        ))
    }
}

/// The open forms in the order they were opened, and the closes asked for. Free of windows, so
/// that what decides about input and closing can be tested.
#[derive(Default)]
pub(super) struct Forms {
    pub(super) slots: Vec<Slot>,
    next: u32,
    pub(super) closing: VecDeque<(FormId, DialogResult)>,
    /// The form whose window is to be moved with the mouse (`Context::drag_window`).
    pub(super) drag: Option<FormId>,
    /// Forms whose windows are to flash, and when (`Context::flash_if_minimized`,
    /// `Context::flash_if_inactive`).
    pub(super) flash: Vec<(FormId, Flash)>,
    /// Forms whose windows are to come to the front (`Context::bring_to_front`).
    pub(super) front: Vec<FormId>,
    /// Forms whose minimized windows are to be restored first (`Context::restore`).
    pub(super) restore: Vec<FormId>,
    /// Forms whose windows are to take the size of their forms (`Context::set_form_size`).
    pub(super) sized: Vec<FormId>,
    /// Forms whose windows are to stay above the others or no longer (`Context::set_on_top`).
    pub(super) topped: Vec<FormId>,
    /// The forms of the main form are being closed before it (`close_owned_first`).
    ending: bool,
    /// `AppEvent::Preparing` is to come once more (`Context::prepare_again`).
    pub(super) prepare_again: bool,
    /// The appearance asked for and not yet applied (`Context::set_appearance`).
    pub(super) appearance: Option<Appearance>,
    /// Without windows ([`Harness`]): another program is in front.
    inactive: bool,
}

impl Forms {
    pub(super) fn open(&mut self, mut root: Control, owner: Option<FormId>, modal: bool) -> FormId {
        let id = FormId(self.next);
        self.next += 1;
        let interaction = Interaction::new(&mut root);
        self.slots.push(Slot { id, root, interaction, owner, modal, changed: true });
        id
    }

    pub(super) fn index(&self, id: FormId) -> Option<usize> {
        self.slots.iter().position(|s| s.id == id)
    }

    pub(super) fn get(&self, id: FormId) -> Option<&Slot> {
        self.slots.iter().find(|s| s.id == id)
    }

    /// The form, to change it: its window is drawn anew afterwards (`Host::redraw_changed`).
    pub(super) fn get_mut(&mut self, id: FormId) -> Option<&mut Slot> {
        let s = self.slot(id)?;
        s.changed = true;
        Some(s)
    }

    /// The form for the host's own work, which asks for a new frame itself where one is needed.
    pub(super) fn slot(&mut self, id: FormId) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.id == id)
    }

    /// The modal form that takes the input away from `id`: the last one opened after it.
    /// A modal dialog disables every window open at that time, not only the owner.
    pub(super) fn blocker(&self, id: FormId) -> Option<FormId> {
        let i = self.index(id)?;
        self.slots[i + 1..].iter().rev().find(|s| s.modal).map(|s| s.id)
    }

    /// Form `id` opened or changed while another program is in front: the window without an
    /// owner above it flashes, the one with a button in the task bar.
    pub(super) fn ask_attention(&mut self, id: FormId) {
        let mut top = id;
        while let Some(owner) = self.get(top).and_then(|s| s.owner) {
            top = owner;
        }
        if !self.flash.contains(&(top, Flash::Inactive)) {
            self.flash.push((top, Flash::Inactive));
        }
    }

    /// Asks to close `id` (done by the host after the program's callback returns).
    pub(super) fn request_close(&mut self, id: FormId, result: DialogResult) {
        if self.index(id).is_some() && !self.closing.iter().any(|&(c, _)| c == id) {
            self.closing.push_back((id, result));
        }
    }

    /// A form of its own (the main form) closing: the forms it owns close first, last opened
    /// first, with `DialogResult::Cancel`, each reported to it as a dialog closed by the user
    /// would be (the station dialog keeps its station, the link inspector its position); true if
    /// they were queued before it.
    pub(super) fn close_owned_first(&mut self, id: FormId, result: DialogResult) -> bool {
        if self.ending || self.get(id).is_none_or(|s| s.owner.is_some()) {
            return false;
        }
        let owned: Vec<FormId> =
            self.slots.iter().filter(|s| s.owner == Some(id)).map(|s| s.id).collect();
        if owned.is_empty() {
            return false;
        }
        self.ending = true;
        for o in owned.into_iter().rev() {
            self.closing.push_back((o, DialogResult::Cancel));
        }
        self.closing.push_back((id, result));
        true
    }

    /// Carries out the next close asked for, as far as the forms are concerned (the part the
    /// host and `Harness` share): the forms removed, the closed one last with the forms it
    /// owned before it; None when no close waits. A form of its own queues the forms it owns
    /// first ([`Self::close_owned_first`]) and is taken up after them.
    pub(super) fn settle_close(&mut self) -> Option<Vec<Closed>> {
        while let Some((id, result)) = self.closing.pop_front() {
            if !self.close_owned_first(id, result) {
                return Some(self.remove(id, result));
            }
        }
        None
    }

    /// Removes `id` with the forms it owns, directly or not; those close first, last opened
    /// first, with `DialogResult::Cancel`.
    pub(super) fn remove(&mut self, id: FormId, result: DialogResult) -> Vec<Closed> {
        let Some(start) = self.index(id) else { return Vec::new() };
        let mut gone = vec![id];
        for s in &self.slots[start + 1..] {
            if s.owner.is_some_and(|o| gone.contains(&o)) {
                gone.push(s.id);
            }
        }
        self.closing.retain(|(c, _)| !gone.contains(c));
        gone.iter()
            .rev()
            .map(|&g| {
                let s = self.slots.remove(self.index(g).expect("open form"));
                Closed {
                    id: g,
                    owner: s.owner,
                    result: if g == id { result } else { DialogResult::Cancel },
                    root: s.root,
                }
            })
            .collect()
    }
}

/// What the program's callback may do: look at and change the open forms, open dialogs and
/// close forms. Opening and closing take effect when the callback returns.
pub struct Context<'a> {
    pub(super) forms: &'a mut Forms,
    pub(super) fonts: &'a Fonts,
    pub(super) form: FormId,
    /// The windows of the forms, for `update` (none without windows, `Harness`).
    pub(super) windows: Option<&'a mut HashMap<FormId, FormWindow>>,
}

impl<'a> Context<'a> {
    /// Draws form `id` at once if it has a window, e.g. a status shown while the
    /// program works without returning to the event loop.
    pub fn update(&mut self, id: FormId) {
        let Some(windows) = self.windows.as_deref_mut() else { return };
        let (Some(s), Some(f)) = (self.forms.slot(id), windows.get_mut(&id)) else { return };
        paint_form(self.fonts, s, f, false);
    }

    /// Whether the program is the active one: one of its windows has the focus.
    pub fn program_active(&self) -> bool {
        match self.windows.as_deref() {
            Some(w) => w.values().any(|w| w.focused),
            None => !self.forms.inactive,
        }
    }

    /// The form the event is about (for `AppEvent::Closed` the owner of the closed form).
    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn fonts(&self) -> &'a Fonts {
        self.fonts
    }

    /// The controls of the form the event is about, to read them.
    pub fn view(&self) -> &Control {
        &self.forms.get(self.form).expect("the form of an event is open").root
    }

    /// The controls of an open form, to read them.
    pub fn peek(&self, id: FormId) -> Option<&Control> {
        self.forms.get(id).map(|s| &s.root)
    }

    /// The controls of the form the event is about, to change them: its window is drawn anew
    /// ([`view`](Self::view) reads them without).
    pub fn root(&mut self) -> &mut Control {
        &mut self.forms.get_mut(self.form).expect("the form of an event is open").root
    }

    /// The hints over the consoles of form `id` that show them (`widget::Console::hints`).
    pub fn set_console_hints(&mut self, id: FormId, hints: std::rc::Rc<dyn crate::console::Hints>) {
        if let Some(s) = self.forms.get_mut(id) {
            s.interaction.console_hints = Some(crate::console::HintSource(hints));
        }
    }

    /// The controls of an open form, to change them: its window is drawn anew
    /// ([`peek`](Self::peek) reads them without).
    pub fn get(&mut self, id: FormId) -> Option<&mut Control> {
        self.forms.get_mut(id).map(|s| &mut s.root)
    }

    /// An open form by its name (e.g. `SettingsForm`).
    pub fn find(&self, name: &str) -> Option<FormId> {
        self.forms.slots.iter().find(|s| s.root.name == name).map(|s| s.id)
    }

    /// The open forms in the order they were opened (closes asked for not yet carried out).
    pub fn open_forms(&self) -> Vec<FormId> {
        self.forms.slots.iter().map(|s| s.id).collect()
    }

    /// Opens `root` as a modal dialog of this form (without a nested loop): until
    /// it closes, the forms open now get no input. Its result comes as `AppEvent::Closed`.
    pub fn show_modal(&mut self, root: Control) -> FormId {
        self.forms.open(root, Some(self.form), true)
    }

    /// Opens `root` as a modal dialog of the open form `owner` (a message of a dialog that
    /// comes later, e.g. after an answer of another thread); without that form of this one.
    pub fn show_modal_owned(&mut self, owner: FormId, root: Control) -> FormId {
        let owner = if self.forms.get(owner).is_some() { owner } else { self.form };
        self.forms.open(root, Some(owner), true)
    }

    /// Opens `root` as a modeless window owned by this form; it closes with its owner.
    pub fn show(&mut self, root: Control) -> FormId {
        self.forms.open(root, Some(self.form), false)
    }

    /// Opens `root` as a modeless window owned by the form `owner` (another than the one whose
    /// event this is, e.g. the main window for a window opened from a dialog). Without that
    /// form it is owned by this one.
    pub fn show_owned(&mut self, owner: FormId, root: Control) -> FormId {
        let owner = if self.forms.get(owner).is_some() { owner } else { self.form };
        self.forms.open(root, Some(owner), false)
    }

    /// During `AppEvent::Preparing`: the forms opened now get their windows, drawn at once,
    /// those closed now go, and `Preparing` comes once more before the main window gets its
    /// own (a step of the start that shows a window of its own while it runs, as the
    /// database check does).
    pub fn prepare_again(&mut self) {
        self.forms.prepare_again = true;
    }

    /// Writes where the window of form `id` is into its controls, as closing it does: for a
    /// program that keeps its place before the form has closed (macOS: the end of the session
    /// gives no time for the close).
    pub fn store_placement(&mut self, id: FormId) {
        let Some(windows) = self.windows.as_deref_mut() else { return };
        let (Some(s), Some(f)) = (self.forms.slot(id), windows.get(&id)) else { return };
        f.store_placement(&mut s.root);
    }

    /// Closes the form `id` with this `DialogResult` (`Flow::Close` closes the event's form).
    pub fn close(&mut self, id: FormId, result: DialogResult) {
        self.forms.request_close(id, result);
    }

    /// Moves the event's form's window with the mouse while the left button stays down (as
    /// dragging its caption does). Only during `AppEvent::MouseDown` of the left button.
    pub fn drag_window(&mut self) {
        self.forms.drag = Some(self.form);
    }

    /// Flashes the taskbar button of form `id` if its window is minimized (`FlashWindow` when
    /// the window is not visible), until it is activated.
    pub fn flash_if_minimized(&mut self, id: FormId) {
        self.forms.flash.push((id, Flash::Minimized));
    }

    /// Flashes the taskbar button of form `id` (bounces the Dock icon on macOS) if its window
    /// is minimized or the program is not the active one, until it is activated.
    pub fn flash_if_inactive(&mut self, id: FormId) {
        self.forms.flash.push((id, Flash::Inactive));
    }

    /// Draws the program light, dark or as the system is set, from now on: every window is
    /// painted again, the frames follow. Until it is called the colours stay as they are.
    pub fn set_appearance(&mut self, a: Appearance) {
        self.forms.appearance = Some(a);
    }

    /// Gives form `id` the client size `w` × `h` (a dialog that shows more or less): it lays
    /// out at once (its anchors), its window follows.
    pub fn set_form_size(&mut self, id: FormId, w: i32, h: i32) {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(id) else { return };
        s.root.set_size(w, h, fonts);
        self.forms.sized.push(id);
    }

    /// Has the window of form `id` stay above the others, or no longer.
    pub fn set_on_top(&mut self, id: FormId, on: bool) {
        let Some(w) = self.forms.get_mut(id).and_then(|s| s.root.window_mut()) else { return };
        if std::mem::replace(&mut w.stay_on_top, on) != on {
            self.forms.topped.push(id);
        }
    }

    /// Brings the window of form `id` to the front and activates it.
    pub fn bring_to_front(&mut self, id: FormId) {
        self.forms.front.push(id);
    }

    /// Restores the window of form `id` if it is minimized and brings it to the front
    /// (`ShowWindow(SW_RESTORE)`, `SetForegroundWindow`).
    pub fn restore(&mut self, id: FormId) {
        self.forms.restore.push(id);
        self.forms.front.push(id);
    }

    /// Moves the focus on form `id` to the control `name`.
    pub fn set_focus(&mut self, id: FormId, name: &str) -> bool {
        let Some(s) = self.forms.get_mut(id) else { return false };
        s.interaction.set_focus(&mut s.root, name)
    }

    /// The name of the focused control of the event's form.
    pub fn focused(&self) -> Option<String> {
        let s = self.forms.slots.iter().find(|s| s.id == self.form)?;
        s.interaction.focused_name(&s.root).map(str::to_string)
    }

    /// Opens the menu of the menu bar item `name` of the event's form as the keys do, see
    /// `Interaction::open_bar_menu`.
    pub fn open_bar_menu(&mut self, name: &str) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        s.interaction.open_bar_menu(&mut s.root, fonts, name)
    }

    /// Opens the context menu `name` on the event's form at (`x`, `y`) (form
    /// coordinates; `context_point` for the place asked for), see `Interaction::popup`.
    pub fn popup(&mut self, name: &str, x: i32, y: i32) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        s.interaction.popup(&mut s.root, fonts, name, x, y)
    }

    /// Opens the menu `name` below the control `below` of the event's form (a button with a
    /// menu), see `Interaction::popup_below`.
    pub fn popup_below(&mut self, name: &str, below: &str) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        s.interaction.popup_below(&mut s.root, fonts, name, below)
    }

    /// Opens a context menu built by the program on the event's form, see
    /// `Interaction::popup_menu`.
    pub fn popup_menu(&mut self, menu: widget::PopupMenu, x: i32, y: i32) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        s.interaction.popup_menu(&mut s.root, fonts, menu, x, y)
    }

    /// Where the event's form last asked for a context menu (`Event::ContextPopup`).
    pub fn context_point(&self) -> (i32, i32) {
        self.forms
            .slots
            .iter()
            .find(|s| s.id == self.form)
            .map(|s| s.interaction.context_point())
            .unwrap_or_default()
    }

    /// Shows `text` (its short hint) at (`x`, `y`) of the event's form until the next key
    /// (the key hint, Ctrl+H).
    pub fn show_key_hint(&mut self, text: &str, x: i32, y: i32) -> bool {
        let face = crate::hint::hint_face(self.fonts);
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        let bounds = Rect::new(0, 0, s.root.rect.w, s.root.rect.h);
        s.interaction.hint.show_key_hint(text, x, y, &face, bounds)
    }

    /// Puts `text` on the clipboard (a Copy button).
    pub fn copy_text(&mut self, text: &str) {
        if let Some(s) = self.forms.get(self.form) {
            s.interaction.copy_text(text);
        }
    }

    /// Runs an edit command on the input line or console `name` of the event's form, see
    /// `Interaction::input_command`. Returns whether the control took it.
    pub fn input_command(&mut self, name: &str, cmd: crate::edit::MenuCommand) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        !s.interaction.input_command(&mut s.root, fonts, name, cmd).is_empty()
            || s.root.find(name).is_some_and(|c| c.input_line().is_some() || c.console().is_some())
    }

    /// Puts the caret of the input line `name` of the event's form at the end of its text.
    pub fn input_caret_to_end(&mut self, name: &str) {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return };
        s.interaction.input_caret_to_end(&mut s.root, fonts, name);
    }

    /// Replaces the selection of the input line `name` of the event's form with `text`;
    /// false if there is no such input line.
    pub fn input_insert(&mut self, name: &str, text: &str) -> bool {
        let fonts = self.fonts;
        let Some(s) = self.forms.get_mut(self.form) else { return false };
        s.interaction.input_insert(&mut s.root, fonts, name, text);
        s.root.find(name).is_some_and(|c| c.input_line().is_some())
    }
}

/// Forms without windows, for tests of a program's handler: events go to the handler as
/// `run_app` passes them, closes are carried out and reported to the owners.
pub struct Harness<'f> {
    forms: Forms,
    fonts: &'f Fonts,
}

impl<'f> Harness<'f> {
    pub fn new(fonts: &'f Fonts) -> Self {
        Harness { forms: Forms::default(), fonts }
    }

    /// Opens a form of its own (the main form).
    pub fn open(&mut self, root: Control) -> FormId {
        self.forms.open(root, None, false)
    }

    pub fn get(&mut self, id: FormId) -> Option<&mut Control> {
        self.forms.get_mut(id).map(|s| &mut s.root)
    }

    /// The names of the forms whose windows would have been drawn anew since the last call.
    pub fn take_changed(&mut self) -> Vec<String> {
        let changed = |s: &mut Slot| std::mem::take(&mut s.changed).then(|| s.root.name.clone());
        self.forms.slots.iter_mut().filter_map(changed).collect()
    }

    /// Whether the program is the active one (`Context::program_active`), as at first.
    pub fn set_active(&mut self, active: bool) {
        self.forms.inactive = !active;
    }

    /// Form `id` drawn with its open menus and its hint, as its window shows it.
    pub fn render<'s>(
        &self,
        id: FormId,
        fonts: impl Into<crate::font::ScaledFonts<'s>>,
    ) -> Option<crate::bitmap::Bitmap> {
        self.forms.get(id).map(|s| s.interaction.render(&s.root, fonts))
    }

    /// An open form by its name.
    pub fn find(&self, name: &str) -> Option<FormId> {
        self.forms.slots.iter().find(|s| s.root.name == name).map(|s| s.id)
    }

    /// Whether form `id` shows a context menu (`Context::popup_menu`).
    pub fn popup_open(&self, id: FormId) -> bool {
        self.forms.slots.iter().any(|s| s.id == id && s.interaction.menus.is_popup())
    }

    /// How many menus form `id` shows open (a bar item's menu and its submenus, or a context
    /// menu and its submenus).
    pub fn menus_open(&self, id: FormId) -> usize {
        let s = self.forms.slots.iter().find(|s| s.id == id);
        s.map_or(0, |s| s.interaction.menus.popup_rects().len())
    }

    /// The names of the open forms, in the order they were opened.
    pub fn names(&self) -> Vec<String> {
        self.forms.slots.iter().map(|s| s.root.name.clone()).collect()
    }

    /// The forms brought to the front (`Context::bring_to_front`) since the last call.
    pub fn take_fronted(&mut self) -> Vec<FormId> {
        std::mem::take(&mut self.forms.front)
    }

    /// Moves the focus on form `id` to the control `name` (as a click on it would).
    pub fn set_focus(&mut self, id: FormId, name: &str) -> bool {
        let Some(s) = self.forms.get_mut(id) else { return false };
        s.interaction.set_focus(&mut s.root, name)
    }

    /// Whether `id` is a modal dialog.
    pub fn is_modal(&self, id: FormId) -> bool {
        self.forms.get(id).is_some_and(|s| s.modal)
    }

    /// Hands `event` about form `id` to `handler`, then carries out the closes asked for.
    pub fn event<H: FnMut(&mut Context, AppEvent) -> Flow>(
        &mut self,
        id: FormId,
        event: AppEvent,
        handler: &mut H,
    ) -> Flow {
        if self.forms.get(id).is_none() {
            return Flow::Continue;
        }
        let close = if let AppEvent::Control(Event::Close(r)) = event { Some(r) } else { None };
        let flow = handler(
            &mut Context { forms: &mut self.forms, fonts: self.fonts, form: id, windows: None },
            event,
        );
        if let Some(r) = closes(flow, close) {
            self.forms.request_close(id, r);
        }
        while let Some(closed) = self.forms.settle_close() {
            for c in closed {
                let Some((o, ev)) = c.report(&self.forms) else { continue };
                let mut cx =
                    Context { forms: &mut self.forms, fonts: self.fonts, form: o, windows: None };
                if let Flow::Close(r) = handler(&mut cx, ev) {
                    self.forms.request_close(o, r);
                }
            }
        }
        flow
    }
}
