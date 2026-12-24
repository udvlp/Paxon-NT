//! View › Device status: a window beside the main window with a line per device, its
//! parameters and state; its context menu calibrates a 6PACK TNC or a PR430.

use paxcore::Command;
use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use super::dialogs::Dialog;
use super::{App, ui};
use crate::Forms;
use crate::forms::device_status::id as dev_status;
use crate::forms::main::id as main_win;

/// The device status window.
struct DeviceStatusDialog;

impl Dialog for DeviceStatusDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == dev_status::DEVICE_LIST => app.update_device_menu(cx.root()),
            Event::Click(n) if n == dev_status::CALIBRATE || n == dev_status::CALIBRATE_STOP => {
                if let Some(port) = app.selected_calibrating(cx.root()) {
                    let minutes = u32::from(n == dev_status::CALIBRATE);
                    app.core.send(Command::Calibrate { port, minutes });
                }
            }
            _ => {}
        }
        Flow::Continue
    }

    /// Its place and size are kept for the next time; the menu item is no longer checked.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.ui.device_status = None;
        app.config.run.windows.device_status = super::main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::DEVICE_STATUS, false);
        }
    }
}

impl App {
    /// Shows or closes the device status.
    pub(super) fn toggle_device_status(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(id) = self.ui.device_status {
            cx.close(id, DialogResult::Cancel);
            return;
        }
        let Ok(mut form) = forms.load(dev_status::FORM, cx.fonts()) else { return };
        let p = self.config.run.windows.device_status;
        // no narrower than designed
        let designed = form.window().and_then(|w| w.outer_size).map(|(w, _)| w);
        let width = designed.unwrap_or(form.rect.w + 16);
        super::main_window::restore_position(&mut form, p, width, cx.fonts());
        let id = self.dialogs.show(cx, form, DeviceStatusDialog);
        self.ui.device_status = Some(id);
        self.fill_device_status(cx);
        self.signal_wake(cx);
    }

    /// The device status: a line per device with its parameters and state.
    pub(super) fn fill_device_status(&self, cx: &mut Context) {
        let Some(id) = self.ui.device_status else { return };
        let rows = crate::device_page::status_rows(
            &self.config.devices,
            self.model.ports.device_context(self.core.drives_agwpe()),
        );
        if let Some(lv) = cx.get(id).and_then(|r| r.find_list_mut(dev_status::DEVICE_LIST)) {
            lv.rows = rows;
        }
        if let Some(root) = cx.get(id) {
            self.update_device_menu(root);
        }
    }

    /// The states of the devices anew, the list otherwise as it is (its selection too).
    pub(super) fn device_status_signals(&self, cx: &mut Context) {
        let Some(id) = self.ui.device_status else { return };
        let rows = crate::device_page::status_rows(
            &self.config.devices,
            self.model.ports.device_context(self.core.drives_agwpe()),
        );
        if let Some(lv) = cx.get(id).and_then(|r| r.find_list_mut(dev_status::DEVICE_LIST)) {
            for (old, new) in lv.rows.iter_mut().zip(rows) {
                old.cells = new.cells;
            }
        }
    }

    /// The core's port of the device selected in the device status if it can calibrate (6PACK,
    /// PR430) and is not disabled.
    fn selected_calibrating(&self, root: &Control) -> Option<paxcore::PortId> {
        let lv = root.find_list(dev_status::DEVICE_LIST)?;
        let i = widgets::lists::selected_row(lv)?;
        let d = self.config.devices.get(i)?;
        let calibrates = !d.disabled
            && matches!(d.kind, config::DeviceKind::Sixpack(_) | config::DeviceKind::Pr430(_));
        if calibrates { self.model.ports.devices.get(i).copied() } else { None }
    }

    /// The context menu of the device status calibrates a 6PACK TNC or a PR430: its items are
    /// there for those devices only (without items it does not open).
    fn update_device_menu(&self, root: &mut Control) {
        let on = self.selected_calibrating(root).is_some();
        if let Some(lv) = root.find_mut(dev_status::DEVICE_LIST) {
            for item in lv.menus.iter_mut().flat_map(|m| m.items.iter_mut()) {
                item.visible = on;
            }
        }
    }
}
