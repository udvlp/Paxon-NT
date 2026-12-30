//! The settings of PaxNet, the node (Tools › PaxNet): opening their window, applying them to the
//! node of the core, and following the devices, whose channels it works on. The settings keep
//! PaxNet as a device ([`crate::device_page`]); its neighbours and visitors are in the window of
//! [`super::node_view`].

use config::NodeSettings;
use paxcore::PortId;
use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use crate::controls::{checked, set_caption, set_checked, set_enabled};
use crate::device_page::{DevicePage, PortView};
use crate::forms::main::id as main_win;
use crate::forms::node_device::{self as form, id as node};
use crate::{Forms, node_form};

use super::App;
use super::actions::no_answer;
use super::dialogs::Dialog;
use super::main_window;
use super::settings_dlg::SettingsWindow;
use super::ui::Button;

/// The window while it is open.
pub(super) struct NodeWindow {
    /// The devices as the window shows their channels.
    page: DevicePage,
    /// The settings its controls were filled with.
    settings: NodeSettings,
}

impl NodeWindow {
    /// Puts the settings and the node's state into the window.
    fn show(&mut self, form: &mut Control) {
        self.page.number_ports(&mut self.settings);
        let numbers = self.page.numbers_ports();
        let (channels, access) = (self.page.node_channels(), self.page.access_channels());
        node_form::show(form, &self.settings, &channels, &access, numbers);
        set_caption(form, node::STATUS, &self.page.node_status());
    }
}

impl Dialog for NodeWindow {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == node::PORTS => node_form::channel_changed(cx.root()),
            Event::Change(n) if n == node::NUMBER => node_form::number_changed(cx.root()),
            Event::Exit(n) if n == node::NUMBER => node_form::take_numbers(cx.root()),
            Event::Click(n) if n == node::OK => {
                if !node_form::numbers_fit(cx.root()) {
                    let text = i18n::tr!(i18n::device::NODE_PORT_NUMBER, config::NODE_MAX_PORT);
                    self.ask_for(app, forms, cx, (node::CHANNELS_PAGE, node::NUMBER), &text);
                    return Flow::Continue;
                }
                node_form::take_numbers(cx.root());
                let on = checked(cx.root(), node::RUNNING).unwrap_or(false);
                node_form::read(&mut self.settings, cx.root());
                // without a callsign of its own it would not run
                if on && self.settings.calls().is_empty() {
                    let text = i18n::device::NODE_NO_CALL.text();
                    self.ask_for(app, forms, cx, (node::NODE_PAGE, node::CALL), text);
                    return Flow::Continue;
                }
                if !node_form::mailbox_fits(cx.root()) {
                    let text = i18n::device::NODE_MAILBOX_SSID.text();
                    let field = (node::MAILBOX_PAGE, node::MAILBOX_SSID);
                    self.ask_for(app, forms, cx, field, text);
                    return Flow::Continue;
                }
                app.put_node(cx, self.settings.clone(), on);
                return Flow::Close(DialogResult::Ok);
            }
            Event::Click(n) => {
                node_form::choice_changed(cx.root(), n);
            }
            _ => {}
        }
        Flow::Continue
    }

    /// Its place and size are kept for the next time.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.config.run.windows.node_device = main_window::position_of(root);
    }
}

impl NodeWindow {
    /// Says what is missing; its field, on the page before it, has the focus.
    fn ask_for(
        &self,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        (page, field): (&str, &str),
        text: &str,
    ) {
        let fonts = cx.fonts();
        let root = cx.root();
        if let Some(pages) = root.find_mut(node::PAGES) {
            pages.set_active_page(page);
        }
        root.layout(fonts);
        let form = cx.form();
        cx.set_focus(form, field);
        app.ask(forms, cx, "PaxNet", text, &[Button::Ok], no_answer);
    }
}

impl App {
    /// Tools › PaxNet: the window with the settings of the node. It runs only once the user
    /// switches it on there.
    pub(super) fn open_node_settings(&mut self, forms: &Forms, cx: &mut Context) {
        // open already: it comes to the front
        if let Some((id, _)) = self.dialogs.find_mut::<NodeWindow>() {
            cx.bring_to_front(id);
            return;
        }
        if !self.knows_node() {
            return;
        }
        let mut form = match forms.load(node::FORM, cx.fonts()) {
            Ok(f) => f,
            Err(e) => {
                crate::log::error(format_args!("PaxNet: {e}"));
                return;
            }
        };
        let page = self.device_page();
        let (settings, on) =
            page.node().map_or((NodeSettings::default(), false), |(n, on)| (n.clone(), on));
        let mut w = NodeWindow { page, settings };
        w.show(&mut form);
        // (one of before would lose them)
        set_enabled(&mut form, node::CONVERS_LINKS, self.core.has_convers());
        set_enabled(&mut form, node::COMMANDS, self.core.has_node_commands());
        for name in node::OF_MAILBOX {
            set_enabled(&mut form, name, self.core.has_mailbox());
        }
        set_checked(&mut form, node::RUNNING, on);
        // whose settings: those of a core on another computer say so
        if let Some(name) = self.remote_core_name()
            && let Some(window) = form.window_mut()
        {
            window.caption = format!("{} – {name}", window.caption);
        }
        let p = self.config.run.windows.node_device;
        main_window::restore_position(&mut form, p, form::WIDTH, cx.fonts());
        form.layout(cx.fonts());
        self.dialogs.show(cx, form, w);
    }

    /// The devices of the settings with their ports in the core.
    fn device_page(&self) -> DevicePage {
        let ctx = self.model.ports.device_context(self.core.as_ref());
        DevicePage::new(&self.config.devices, ctx)
    }

    /// PaxNet with the settings `n`, switched on or off: into the settings and to the core. Its
    /// visitors stay if it runs on.
    fn put_node(&mut self, cx: &mut Context, n: NodeSettings, on: bool) {
        let mut page = self.device_page();
        let ops = page.put_node(n, on);
        let before = std::mem::replace(&mut self.config.devices, page.devices());
        self.devices_applied(&page, ops, before);
        // the settings, if they are open, have the devices as they were
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>() {
            s.d.take_node(&page);
        }
        self.send_settings();
        self.beacons_may_rest(cx);
        // View › PaxNet Status comes and goes with it
        if let Some(id) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(id)
        {
            self.status_update(root);
        }
    }

    /// The devices of the settings have changed: the open window shows their channels as they
    /// are now, with what is chosen for them in it.
    pub(super) fn node_devices_changed(&mut self, cx: &mut Context) {
        self.beacons_may_rest(cx);
        let Some((id, _)) = self.dialogs.find_mut::<NodeWindow>() else { return };
        let page = self.device_page();
        let fonts = cx.fonts();
        let Some(root) = cx.get(id) else { return };
        let Some(w) = self.dialogs.get_mut::<NodeWindow>(id) else { return };
        node_form::take_numbers(root);
        node_form::read(&mut w.settings, root);
        page.follow_channels(&mut w.settings, &w.page);
        w.page = page;
        w.show(root);
        root.layout(fonts);
    }

    /// The state of `port` changed: the open window shows that of the node.
    pub(super) fn node_port_state(&mut self, cx: &mut Context, port: PortId, view: PortView) {
        if let Some((id, w)) = self.dialogs.find_mut::<NodeWindow>()
            && let Some(root) = cx.get(id)
        {
            w.page.set_view(port, view);
            set_caption(root, node::STATUS, &w.page.node_status());
        }
    }
}
