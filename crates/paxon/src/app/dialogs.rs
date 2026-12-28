//! Dialogs as objects: each open dialog of the program is a [`Dialog`] in [`Dialogs`], keyed
//! by its form. Its events, keys and closing go to it, and it keeps what it needs about
//! itself (what used to be the program's `Pending` entries and `Option` fields).
//!
//! The dialog is taken out of the register for the call (it gets the whole `App`) and put
//! back afterwards, here and nowhere else. A panic in the call closes its form (PX-7: no
//! window left open without its state) and goes on to the program's crash handling.

use std::any::Any;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow, FormId};

use super::App;
use crate::Forms;

/// An open dialog of the program. `cx` is about the dialog's form, but in
/// [`Dialog::closed`], which gets the context of the form that opened it.
pub(super) trait Dialog: Any {
    /// An event of one of the dialog's controls. `Flow::StayOpen` on `Event::Close` keeps
    /// it open.
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let _ = (app, forms, cx, event);
        Flow::Continue
    }

    /// A key on the dialog (forms with `key_preview`); None: not the dialog's.
    fn key(
        &mut self,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let _ = (app, forms, cx, key, mods);
        None
    }

    /// A mouse button pressed or released on the dialog (`AppEvent::MouseDown`,
    /// `AppEvent::MouseUp`, forms with `mouse_events`).
    fn mouse(&mut self, app: &mut App, cx: &mut Context, event: &AppEvent) -> Flow {
        let _ = (app, cx, event);
        Flow::Continue
    }

    /// The dialog has closed with `result`; `root` holds its controls as they were.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        let _ = (app, forms, cx, result, root);
    }
}

/// The open dialogs.
#[derive(Default)]
pub(super) struct Dialogs {
    pub(super) open: BTreeMap<FormId, Box<dyn Dialog>>,
    /// The order of the columns of their lists, as in the settings (`config::Windows::columns`).
    pub(super) columns: config::ColumnOrders,
}

/// The name of the list `list` of the window `form` in [`config::Windows::columns`].
fn list_name(form: &str, list: &str) -> String {
    format!("{form}/{list}")
}

/// Puts the columns of the lists of the window `root` in the order they were moved to.
pub fn restore_columns(root: &mut Control, orders: &config::ColumnOrders) {
    for (name, order) in orders {
        if let Some((form, list)) = name.split_once('/')
            && form == root.name
            && let Some(lv) = root.find_list_mut(list)
        {
            lv.order = order.clone();
        }
    }
}

impl Dialogs {
    /// The dialog of form `form` if it is a `T`.
    pub(super) fn get_mut<T: Dialog>(&mut self, form: FormId) -> Option<&mut T> {
        let any: &mut dyn Any = self.open.get_mut(&form)?.as_mut();
        any.downcast_mut::<T>()
    }

    /// The open dialogs of type `T` and their forms (not the one whose call is running).
    pub(super) fn all<T: Dialog>(&self) -> impl Iterator<Item = (FormId, &T)> {
        self.open.iter().filter_map(|(&form, d)| {
            let any: &dyn Any = d.as_ref();
            any.downcast_ref::<T>().map(|d| (form, d))
        })
    }

    /// The open dialogs of type `T`, to change.
    pub(super) fn all_mut<T: Dialog>(&mut self) -> impl Iterator<Item = (FormId, &mut T)> {
        self.open.iter_mut().filter_map(|(&form, d)| {
            let any: &mut dyn Any = d.as_mut();
            any.downcast_mut::<T>().map(|d| (form, d))
        })
    }

    /// Registers `dialog` for `form`, a form the program has shown already.
    pub(super) fn add(&mut self, form: FormId, dialog: impl Dialog + 'static) {
        self.open.insert(form, Box::new(dialog));
    }

    /// The open dialog of type `T` (the first, if there are several) and its form; for state
    /// the core's events change. Not the dialog whose call is running.
    pub(super) fn find_mut<T: Dialog>(&mut self) -> Option<(FormId, &mut T)> {
        self.open.iter_mut().find_map(|(&form, d)| {
            let any: &mut dyn Any = d.as_mut();
            any.downcast_mut::<T>().map(|d| (form, d))
        })
    }

    /// Shows `root` as a window of the event's form (not modal), handled by `dialog`.
    pub(super) fn show(
        &mut self,
        cx: &mut Context,
        mut root: Control,
        dialog: impl Dialog + 'static,
    ) -> FormId {
        restore_columns(&mut root, &self.columns);
        let id = cx.show(root);
        self.open.insert(id, Box::new(dialog));
        id
    }

    /// Shows `root` as a modal dialog of the event's form, handled by `dialog`.
    pub(super) fn show_modal(
        &mut self,
        cx: &mut Context,
        mut root: Control,
        dialog: impl Dialog + 'static,
    ) -> FormId {
        restore_columns(&mut root, &self.columns);
        let id = cx.show_modal(root);
        self.open.insert(id, Box::new(dialog));
        id
    }
}

impl App {
    /// The columns of the list `list` of the event's form were moved: they are so again when the
    /// window opens the next time.
    pub(super) fn columns_moved(&mut self, cx: &mut Context, list: &str) {
        let root = cx.root();
        let Some(order) = root.find_list(list).map(|lv| lv.order.clone()) else { return };
        let name = list_name(&root.name, list);
        let columns = &mut self.config.run.windows.columns;
        if order.is_sorted() {
            columns.remove(&name);
        } else {
            columns.insert(name, order);
        }
        self.dialogs.columns = columns.clone();
    }

    /// Calls `f` with the dialog of the event's form taken out of the register; None if the
    /// form is none of them. A panic closes the form.
    fn with_dialog<R>(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        f: impl FnOnce(&mut dyn Dialog, &mut App, &Forms, &mut Context) -> R,
    ) -> Option<R> {
        let form = cx.form();
        let mut d = self.dialogs.open.remove(&form)?;
        match catch_unwind(AssertUnwindSafe(|| f(d.as_mut(), self, forms, cx))) {
            Ok(r) => {
                self.dialogs.open.insert(form, d);
                Some(r)
            }
            Err(panic) => {
                cx.close(form, DialogResult::Cancel);
                resume_unwind(panic)
            }
        }
    }

    /// Calls `f` with the open dialog of type `T` taken out of the register (the first, if
    /// there are several); None if none is open. It goes back afterwards, after a panic too.
    pub(super) fn with_dialog_of<T: Dialog, R>(
        &mut self,
        f: impl FnOnce(&mut App, &mut T) -> R,
    ) -> Option<R> {
        let form = self.dialogs.find_mut::<T>()?.0;
        self.with_dialog_at(form, f)
    }

    /// Calls `f` with the dialog of form `form`, if it is a `T`, taken out of the register;
    /// it goes back afterwards, after a panic too.
    pub(super) fn with_dialog_at<T: Dialog, R>(
        &mut self,
        form: FormId,
        f: impl FnOnce(&mut App, &mut T) -> R,
    ) -> Option<R> {
        self.dialogs.get_mut::<T>(form)?;
        let d: Box<dyn Any> = self.dialogs.open.remove(&form)?;
        let mut d = d.downcast::<T>().ok()?;
        let r = catch_unwind(AssertUnwindSafe(|| f(self, &mut d)));
        self.dialogs.open.insert(form, d);
        Some(r.unwrap_or_else(|panic| resume_unwind(panic)))
    }

    /// An event of a control of a dialog; None if the form is no dialog of the register.
    pub(super) fn dialog_control(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        event: &Event,
    ) -> Option<Flow> {
        self.with_dialog(forms, cx, |d, app, forms, cx| d.event(app, forms, cx, event))
    }

    /// A mouse button on a dialog; None if the form is no dialog of the register.
    pub(super) fn dialog_mouse(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        event: &AppEvent,
    ) -> Option<Flow> {
        self.with_dialog(forms, cx, |d, app, _, cx| d.mouse(app, cx, event))
    }

    /// A key on a dialog; None if it is not the dialog's.
    pub(super) fn dialog_key(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        self.with_dialog(forms, cx, |d, app, forms, cx| d.key(app, forms, cx, key, mods)).flatten()
    }

    /// Form `closed`, opened by the event's form, has closed; false if it was no dialog of the
    /// register.
    pub(super) fn dialog_closed(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        closed: FormId,
        result: DialogResult,
        root: &mut Control,
    ) -> bool {
        let Some(d) = self.dialogs.open.remove(&closed) else { return false };
        d.closed(self, forms, cx, result, root);
        true
    }
}
