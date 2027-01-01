//! The settings dialog: opening it, its replies (sound files and schemes, the device page)
//! and applying the settings to the core, the devices and the main window.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::device_page::{CalibrateClick, DeviceContext, DeviceOp, DevicePage};
use crate::settings_form::{self, Loader, Reply, SettingsDialog};
use crate::setup;
use crate::state;
use config::Config;
use paxcore::Command;
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};
use widgets::{Control, Fonts};

use crate::Forms;
use crate::forms::devices::id as devices;
use crate::forms::main::id as main_win;
use crate::forms::paxon_device::id as paxon_port;
use crate::forms::settings::id as settings;
use crate::forms::sounds::id as sounds;

use super::dialogs::Dialog;
use super::main_window::{self, apply_colors, fit_channel_controls, fit_console_rows};
use super::start::start_device;
use super::{App, MONITOR_VIEW, console_name, input_name, ui};

/// The settings dialog while it is open.
pub(super) struct SettingsWindow {
    pub(super) d: SettingsDialog,
}

/// A dialog the settings opened (a device's, a callsign's, a colour's ...); the settings
/// dialog's state handles it.
struct SettingsChild;

impl Dialog for SettingsWindow {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        let d = &mut self.d;
        let fonts = cx.fonts();
        let load = |unit: &str| forms.load(unit, fonts).ok();
        let loader = Loader { fonts, load: &load };
        match event {
            // the link to the station database on the texts, remote and sounds pages
            Event::Click(n) if settings_form::DATABASE_LINKS.contains(&n.as_str()) => {
                app.open_stations(forms, cx);
            }
            // a page shown for the first time: its first control gets the focus
            Event::Change(n) if n == settings::PAGES => {
                if let Some(name) = d.page_change(cx.root()) {
                    let id = cx.form();
                    cx.set_focus(id, &name);
                }
                // the device page shows how the soundmodems receive (`signal_wake`, once this
                // call is over)
                (app.wake)();
            }
            Event::DoubleClick(name) => {
                let reply = d.double_click(cx.root(), name, &loader);
                app.settings_reply(cx, Some(d), reply);
            }
            Event::Change(name) => {
                d.change(cx.root(), name);
            }
            Event::RowMoved(name, from, to) => d.row_moved(cx.root(), name, *from, *to),
            Event::Click(name) => match name.as_str() {
                settings::OK => {
                    if !app.ask_rows(forms, cx, d, true) {
                        return Flow::Close(DialogResult::Ok);
                    }
                }
                settings::CANCEL => return Flow::Close(DialogResult::Cancel),
                settings::APPLY => {
                    if !app.ask_rows(forms, cx, d, false) {
                        app.settings_apply(cx, d);
                    }
                }
                devices::CALIBRATE => {
                    // (the focus on the device list, as with the other buttons of the page)
                    let id = cx.form();
                    cx.set_focus(id, crate::device_page::LIST);
                    match d.devices().calibrate_click(cx.root()) {
                        Some(CalibrateClick::Tnc { port, start }) => app.calibrate(port, start),
                        Some(CalibrateClick::StopTest(port)) => app.test_signal(port, None),
                        Some(CalibrateClick::TestMenu) => {
                            cx.popup_below(devices::TEST_MENU, devices::CALIBRATE);
                        }
                        None => {}
                    }
                    d.set_calibrations(cx.root(), &app.model.ports.calibrations);
                }
                devices::CHECK => {
                    let id = cx.form();
                    cx.set_focus(id, crate::device_page::LIST);
                    if let Some((port, name)) = d.devices().checked(cx.root()) {
                        app.open_port_check(forms, cx, port, &name);
                    }
                }
                n if let Some(signal) = devices::test_signal(n) => {
                    if let Some(port) = d.devices().tests(cx.root(), signal) {
                        app.test_signal(port, Some(signal));
                        d.set_calibrations(cx.root(), &app.model.ports.calibrations);
                    }
                }
                n => {
                    // the buttons of the device page leave the focus on the device list (also
                    // once the dialog they open has closed)
                    if matches!(
                        n,
                        devices::ADD
                            | devices::REMOVE
                            | devices::PROPERTIES
                            | devices::UP
                            | devices::DOWN
                            | devices::LEND
                    ) {
                        let id = cx.form();
                        cx.set_focus(id, crate::device_page::LIST);
                    }
                    let reply = d.click(cx.root(), n, &loader);
                    // a core on another computer: its folders
                    if let Reply::PickFolder { edit, .. } = &reply
                        && app.remote_core()
                    {
                        let folders = app.default_folders().unwrap_or_default();
                        let remote = *edit == crate::forms::files::id::REMOTE_FOLDER;
                        let pick = super::core_files::Pick {
                            form: cx.form(),
                            edit: edit.to_string(),
                            default: if remote { folders.remote } else { folders.receive },
                        };
                        app.open_core_files(forms, cx, Some(pick));
                    } else {
                        app.settings_reply(cx, Some(d), reply);
                    }
                }
            },
            _ => {}
        }
        Flow::Continue
    }

    /// The device list: Ctrl+Up/Down move the device.
    fn key(
        &mut self,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        if !(matches!(key, Key::Up | Key::Down)
            && mods.ctrl
            && !mods.alt
            && !mods.shift
            && cx.focused().as_deref() == Some(crate::device_page::LIST))
        {
            return None;
        }
        let button = if key == Key::Up { devices::UP } else { devices::DOWN };
        self.event(app, forms, cx, &Event::Click(button.into()));
        Some(Flow::UsedUp)
    }

    /// OK: the pages applied; closed otherwise, the changes are dropped.
    fn closed(
        mut self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        // (its place and size for the next time, whatever becomes of the settings)
        app.config.run.windows.settings = main_window::position_of(root);
        if result != DialogResult::Ok {
            return;
        }
        let old = app.config.clone();
        app.take_settings(root, &mut self.d);
        app.node_devices_changed(cx);
        app.settings_changed(cx);
        app.display_changed(cx, &old);
    }
}

impl Dialog for SettingsChild {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        if cx.root().name == paxon_port::FORM && *event == Event::Click(paxon_port::ASK.into()) {
            app.ask_other_ports(cx);
            return Flow::Continue;
        }
        let result = app.with_dialog_of::<SettingsWindow, _>(|_, s| {
            if s.d.owns_modal(&cx.root().name) { s.d.modal_event(cx.root(), event) } else { None }
        });
        match result.flatten() {
            Some(r) => Flow::Close(r),
            None => Flow::Continue,
        }
    }

    /// The settings dialog goes on (the dialog stays where it is: an error in it must not lose
    /// it, PX-7).
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        root: &mut Control,
    ) {
        if cx.root().name != settings::FORM {
            return;
        }
        let id = cx.form();
        app.with_dialog_at::<SettingsWindow, _>(id, |app, s| {
            if !s.d.owns_modal(&root.name) {
                return;
            }
            let fonts = cx.fonts();
            let load = |unit: &str| forms.load(unit, fonts).ok();
            let loader = Loader { fonts, load: &load };
            let reply = s.d.modal_closed(cx.root(), root, result, &loader);
            app.config.display.custom_colors = s.d.custom_colors.clone();
            app.settings_reply(cx, Some(&mut s.d), reply);
        });
    }
}

impl App {
    /// The dialog with the settings, the texts form on its page.
    pub(super) fn open_settings(&mut self, forms: &Forms, cx: &mut Context) {
        // open already: it comes to the front
        if let Some((id, _)) = self.dialogs.find_mut::<SettingsWindow>() {
            cx.bring_to_front(id);
            return;
        }
        let Some((mut dialog, mut d)) = settings_dialog(
            forms,
            cx.fonts(),
            &self.config,
            self.model.ports.device_context(self.core.as_ref()),
            self.default_folders(),
            self.core
                .filters_monitor()
                .then(|| self.air_channels().into_iter().map(|c| (c.name, c.id)).collect()),
            self.core.greets_away(),
        ) else {
            return;
        };
        // whose settings: those of a core on another computer say so
        d.computer = self.remote_core_name();
        if let Some(name) = &d.computer
            && let Some(w) = dialog.window_mut()
        {
            w.caption = format!("{} – {name}", w.caption);
        }
        let p = self.config.run.windows.settings;
        let least = dialog.window().map_or(0, |w| w.min_width);
        main_window::restore_position(&mut dialog, p, least, cx.fonts());
        #[cfg(target_family = "wasm")]
        super::page::page_settings(&mut dialog);
        dialog.layout(cx.fonts());
        self.dialogs.show(cx, dialog, SettingsWindow { d });
        // the devices of the core's computer as they are now (USB adapters come and go)
        let request = self.new_request();
        self.core.send(Command::ListHardware { request });
    }

    /// The settings on the devices' page: a click on the devices' symbol in the menu bar.
    pub(super) fn open_device_settings(&mut self, forms: &Forms, cx: &mut Context) {
        self.open_settings(forms, cx);
        let fonts = cx.fonts();
        let Some((id, s)) = self.dialogs.find_mut::<SettingsWindow>() else { return };
        let Some(root) = cx.get(id) else { return };
        s.d.show_page(root, settings_form::PAGE_DEVICES);
        root.layout(fonts);
        cx.set_focus(id, crate::device_page::LIST);
        // how the soundmodems receive (`signal_wake`)
        (self.wake)();
    }

    /// The device page of the open settings, and the window of PaxNet, show the state of `port`
    /// as it is now.
    pub(super) fn device_page_state(&mut self, cx: &mut Context, port: paxcore::PortId) {
        let view = self.model.ports.view(port);
        if let Some((id, s)) = self.dialogs.find_mut::<SettingsWindow>()
            && let Some(root) = cx.get(id)
        {
            s.d.port_status(root, port, view.clone());
        }
        self.node_port_state(cx, port, view);
    }

    /// The device page of the open settings words the states of all devices anew.
    pub(super) fn device_page_states(&mut self, cx: &mut Context) {
        for port in self.model.ports.devices.clone() {
            self.device_page_state(cx, port);
        }
    }

    /// The core has told which devices its computer has.
    pub(super) fn hardware_told(&mut self, cx: &mut Context, hardware: paxcore::Hardware) {
        if let Some((form, s)) = self.dialogs.find_mut::<SettingsWindow>() {
            s.d.set_hardware(cx.get(form), hardware.clone());
        }
        self.model.ports.hardware = hardware;
        self.update_port_lists(cx);
    }

    /// The core asks the Paxon of the access line in the open dialog which ports it lends.
    fn ask_other_ports(&mut self, cx: &mut Context) {
        let request = self.new_request();
        self.ui.other_ports = Some(request);
        let access = crate::device_page::access_entered(cx.root());
        let asking = i18n::device::PAXON_CONNECTING.text();
        crate::controls::set_caption(cx.root(), paxon_port::ANSWER, asking);
        self.core.send(Command::OtherPorts { request, access });
    }

    /// The answer, for the dialog that asked last.
    pub(super) fn other_ports_told(
        &mut self,
        cx: &mut Context,
        request: paxcore::RequestId,
        ports: &[paxcore::LentPort],
        error: &str,
    ) {
        if self.ui.other_ports != Some(request) {
            return;
        }
        self.ui.other_ports = None;
        if let Some(root) = cx.find(paxon_port::FORM).and_then(|id| cx.get(id)) {
            crate::device_page::show_other_ports(root, ports, error);
        }
    }

    /// What a dialog of the settings (`d`, the settings dialog's state) asked for.
    pub(super) fn settings_reply(
        &mut self,
        cx: &mut Context,
        d: Option<&mut SettingsDialog>,
        reply: Reply,
    ) {
        match reply {
            Reply::Show(dialog) => {
                self.dialogs.show_modal(cx, *dialog, SettingsChild);
                // a soundmodem's shows how it receives, many list the serial ports (`signal_wake`
                // and `serial_ports_wake`, once this call is over)
                (self.wake)();
            }
            Reply::PlayWav(file) => {
                // a bare name is one of the default sounds
                let path = PathBuf::from(&file);
                let path = if path.components().count() > 1 {
                    path
                } else {
                    self.folders().sounds.join(path)
                };
                // at once, cutting off the sound playing
                self.sounds.play_now(&path);
            }
            Reply::PickFolder { edit, title } => {
                let dir = PathBuf::from(
                    crate::controls::text(cx.root(), edit).unwrap_or_default().trim(),
                );
                if let Some(f) = self.ui.host.pick_folder(&title, &dir) {
                    crate::controls::set_text(cx.root(), edit, &f.to_string_lossy());
                }
            }
            Reply::PickWav => {
                if let Some(f) = self.pick_wav() {
                    crate::controls::set_text(cx.root(), sounds::WAVE_FILE, &f);
                }
            }
            Reply::LoadScheme => {
                if let Some(scheme) = self.pick_scheme_to_load()
                    && let Some(d) = d
                {
                    d.scheme_loaded(cx.root(), &scheme);
                }
            }
            Reply::SaveScheme => {
                if let Some(path) = self.pick_scheme_to_save()
                    && let Some(d) = d
                {
                    let sounds = d.scheme_sounds(cx.root());
                    self.write_scheme(&path, &sounds);
                }
            }
            Reply::Ignored | Reply::Done => {}
        }
    }

    /// The folder `Sound` with the sound schemes, the default sounds in its subfolder
    /// `Default`, in the data folder; the supplied schemes and sounds are installed into it.
    fn sound_folder(&self) -> PathBuf {
        let sounds = self.folders().sounds;
        sounds.parent().map(Path::to_path_buf).unwrap_or(sounds)
    }

    /// A wave file chosen.
    pub(super) fn pick_wav(&mut self) -> Option<String> {
        use i18n::{sounds as S, tr};
        let dir = self.sound_folder();
        let f =
            self.ui.host.pick_file(tr!(S::OPEN_DIALOG_TITLE), &dir, tr!(S::OPEN_DIALOG_FILTER))?;
        #[cfg(target_family = "wasm")]
        let f = self.page_sound(f, &dir);
        Some(f.to_string_lossy().into_owned())
    }

    /// The scheme chosen, read.
    pub(super) fn pick_scheme_to_load(
        &mut self,
    ) -> Option<BTreeMap<u8, crate::sound_scheme::SchemeSound>> {
        use i18n::{sounds as S, tr};
        let dir = self.sound_folder();
        let path = self.ui.host.pick_file(
            tr!(S::LOAD_DIALOG_TITLE),
            &dir,
            tr!(S::LOAD_SAVE_DIALOG_FILTER),
        )?;
        match crate::sound_scheme::read(&path) {
            Ok(s) => {
                #[cfg(target_family = "wasm")]
                self.page_scheme(&s);
                Some(s)
            }
            // a file that cannot be opened reads as an empty scheme
            Err(e) => {
                crate::log::error(format_args!("{}: {e}", path.display()));
                Some(BTreeMap::new())
            }
        }
    }

    /// The file to save the scheme to (default extension `pxs`),
    /// the dialog in the folder of the schemes.
    pub(super) fn pick_scheme_to_save(&mut self) -> Option<PathBuf> {
        use i18n::{sounds as S, tr};
        let dir = self.sound_folder();
        let _ = portable::fs::create_dir_all(&dir);
        let mut path = self.ui.host.pick_save(
            tr!(S::SAVE_DIALOG_TITLE),
            &dir,
            "",
            tr!(S::LOAD_SAVE_DIALOG_FILTER),
        )?;
        if path.extension().is_none() {
            path.set_extension("pxs");
        }
        Some(path)
    }

    /// Writes a scheme; a bare file name is one of the default sounds.
    pub(super) fn write_scheme(
        &self,
        path: &Path,
        sounds: &[(u8, crate::sound_scheme::SchemeSound)],
    ) {
        let default = self.folders().sounds;
        if let Err(e) = crate::sound_scheme::write(path, sounds, &default) {
            crate::log::error(format_args!("{}: {e}", path.display()));
        }
    }

    /// The device page applied: removed devices end, changed ones
    /// take their settings or start again, added ones start. `before`: the devices of the settings
    /// until now.
    pub(super) fn devices_applied(
        &mut self,
        page: &DevicePage,
        ops: Vec<DeviceOp>,
        before: Vec<config::Device>,
    ) {
        self.beacons_follow(page.renamed());
        self.program_servers_follow(page.renamed());
        let ports = page.ports();
        let old = std::mem::take(&mut self.model.ports.devices);
        self.model.ports.devices = ports.iter().copied().flatten().collect();
        if before != self.config.devices {
            self.devices_changed(super::core_settings::DevicesChanged {
                before: old.into_iter().zip(before).collect(),
                after: self.devices_on_ports(),
            });
        } else if old != self.model.ports.devices {
            self.numbers_sent = true;
        }
        // the devices numbered anew by their place
        self.core.send(Command::DeviceNumbers { numbers: ports });
        self.model.ports.next = page.next_port();
        for op in ops {
            match op {
                DeviceOp::Remove { port } => {
                    self.core.send(Command::RemovePort { port });
                    self.model.ports.remove(port);
                }
                DeviceOp::Start { port, index } => {
                    // a device enabled again takes up the connections it kept
                    let saved = self
                        .config
                        .devices
                        .get_mut(index)
                        .map(|d| std::mem::take(&mut d.saved_connections))
                        .unwrap_or_default();
                    if start_device(&*self.core, &self.config, index, port, &saved) {
                        self.model.ports.link.insert(port);
                    }
                }
                DeviceOp::SetParams { port, params } => {
                    self.core.send(Command::SetParams { port, params });
                }
                DeviceOp::SetInit { port, lines } => {
                    self.core.send(Command::SetInitCommands { port, lines });
                }
                DeviceOp::SetDeinit { port, lines } => {
                    self.core.send(Command::SetDeinitCommands { port, lines });
                }
                DeviceOp::SetKeepalive { port, seconds } => {
                    self.core.send(Command::SetKeepalive { port, seconds });
                }
                DeviceOp::SetAccess { port, access } => {
                    self.core.send(Command::SetChannelAccess { port, access });
                }
                DeviceOp::SetRadio { port, radio } => {
                    self.core.send(Command::SetRadio { port, radio, disconnect: true });
                }
            }
        }
    }

    /// The program's folders on this computer (received files, sounds): as the settings name
    /// them, with a core on another computer the defaults (its folders are not this one's).
    pub(super) fn folders(&self) -> state::Folders {
        let theirs = config::Files::default();
        let files = if self.remote_core() { &theirs } else { &self.config.files };
        state::Folders::new(files, self.data.as_deref())
    }

    /// What empty folders in the core's settings mean on its computer, as it has told; a core
    /// on this computer that does not tell (before 4.0.4044) has this computer's, one on
    /// another computer leaves them unknown.
    fn default_folders(&self) -> Option<paxcore::DefaultFolders> {
        self.core_folders
            .clone()
            .or_else(|| (!self.remote_core()).then(|| state::default_folders(self.data.as_deref())))
    }

    /// What follows a change of the settings (OK or Apply): the core and the extensions take
    /// the new ones, the consoles their colours (the number of channels follows the core's
    /// answer, rows and font `display_changed`).
    pub(super) fn settings_changed(&mut self, cx: &mut Context) {
        self.send_settings();
        if let Some(id) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(id)
        {
            let mut c = self.config.clone();
            // only the channels that have consoles
            c.general.channels = self.model.channel_count() as u32;
            apply_colors(root, &c);
            // the active channel again (Delphi's `ActivateChannel (true)` at the end of the
            // general page): its status and actions, e.g. local echo without a connection
            self.status_update(root);
        }
        self.follow_restyle(cx);
        self.show_update_band(cx);
        // ... and the focus back on its input line
        self.focus_input(cx, false);
    }

    /// The core and the extensions take the settings.
    pub(super) fn send_settings(&mut self) {
        self.core.send(Command::Settings {
            settings: setup::core_settings_for_ports(&self.config, &self.model.ports.devices),
        });
        self.core.send(Command::ExtensionSettings {
            settings: Box::new(state::extension_settings(&self.config)),
        });
    }

    /// The settings as the dialog `root` has them into those of the program, the devices to the
    /// core.
    fn take_settings(&mut self, root: &mut Control, d: &mut SettingsDialog) {
        let ctx = self.model.ports.device_context(self.core.as_ref());
        d.follow_devices(root, &self.config, ctx);
        let before = self.config.devices.clone();
        let ops = d.apply(root, &mut self.config);
        if let Some(page) = d.applied_devices() {
            self.devices_applied(page, ops, before);
        }
    }

    /// Apply of the settings dialog (the event's form, `d` its state).
    pub(super) fn settings_apply(&mut self, cx: &mut Context, d: &mut SettingsDialog) {
        let old = self.config.clone();
        self.take_settings(cx.root(), d);
        self.node_devices_changed(cx);
        self.settings_changed(cx);
        self.display_changed(cx, &old);
    }

    /// Other console rows clear the consoles, asked first; OK (`ok`) or Apply goes on after the
    /// answer. False: nothing to ask.
    fn ask_rows(&mut self, forms: &Forms, cx: &mut Context, d: &SettingsDialog, ok: bool) -> bool {
        if d.rows_changed(cx.root(), &self.config).is_none() {
            return false;
        }
        let text = i18n::general::ROWS_CHANGED.text();
        let buttons = [ui::Button::Yes, ui::Button::No];
        let answer = move |app: &mut App, _: &Forms, cx: &mut Context, r| {
            app.rows_answered(cx, r == DialogResult::Yes, ok)
        };
        self.ask(forms, cx, "Paxon", text, &buttons, answer);
        true
    }

    /// The question about the console rows answered (the event's form is the settings
    /// dialog): "Nein" keeps the rows.
    fn rows_answered(&mut self, cx: &mut Context, yes: bool, ok: bool) {
        if cx.root().name != settings::FORM {
            return;
        }
        let id = cx.form();
        self.with_dialog_at::<SettingsWindow, _>(id, |app, s| {
            if !yes {
                s.d.keep_rows(cx.root(), &app.config);
            }
            if ok {
                cx.close(id, DialogResult::Ok);
            } else {
                app.settings_apply(cx, &mut s.d);
            }
        });
    }

    /// What the settings change at once, without a restart: light or dark (every window), the
    /// console rows (the consoles are filled anew from the journals of the core) and the
    /// console font.
    pub(super) fn display_changed(&mut self, cx: &mut Context, old: &Config) {
        if self.config.display.appearance != old.display.appearance {
            cx.set_appearance(super::appearance(self.config.display.appearance));
        }
        let rows = self.config.general.console_rows != old.general.console_rows;
        let (d, was) = (&self.config.display, &old.display);
        let font = d.font_percent != was.font_percent || d.modern_font != was.modern_font;
        if !(rows || font) {
            return;
        }
        let Some(id) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let Some(root) = cx.get(id) else { return };
        let (face, height) = settings_form::console_font(d.font_percent as i64, d.modern_font);
        let consoles =
            (0..=self.model.channel_count()).map(console_name).chain([MONITOR_VIEW.to_string()]);
        for name in consoles.collect::<Vec<_>>() {
            let Some(c) = root.find_mut(&name) else { continue };
            if font {
                c.font.name = face.into();
                c.font.height = height as i32;
            }
        }
        fit_console_rows(root, &self.config, self.model.channel_count());
        if font {
            for no in 0..=self.model.channel_count() {
                if let Some(c) = root.find_mut(&input_name(no)) {
                    c.font.name = face.into();
                    c.font.height = height as i32;
                }
            }
        }
        let mut c = self.config.clone();
        c.general.channels = self.model.channel_count() as u32;
        apply_colors(root, &c);
        self.update_channel_images(root);
        root.layout(fonts);
        if rows {
            self.request_journals();
        }
        self.follow_restyle(cx);
    }

    /// Ctrl+Plus/Minus and Ctrl+wheel in the main window: the console font `steps` of the
    /// display page's sizes larger (< 0 smaller), at once; kept in the settings.
    pub(super) fn zoom(&mut self, cx: &mut Context, steps: i32) {
        let percents = settings_form::FONT_PERCENTS;
        let d = &self.config.display;
        let Some(now) = percents.iter().position(|&p| p == d.font_percent) else { return };
        let to = (now as i64 + i64::from(steps)).clamp(0, percents.len() as i64 - 1) as usize;
        self.zoom_to(cx, percents[to]);
    }

    /// Ctrl+0 in the main window (`percent` 100) and the steps of `zoom`: the console font at
    /// `percent`, at once; kept in the settings.
    pub(super) fn zoom_to(&mut self, cx: &mut Context, percent: u32) {
        if self.config.display.font_percent == percent {
            return;
        }
        let old = self.config.clone();
        self.config.display.font_percent = percent;
        self.display_changed(cx, &old);
    }

    /// The core tells its number of channels (channels in use at the end stay): the consoles,
    /// input lines and buttons of the channels added or removed. The window has the channels
    /// the core runs with, whatever its settings say, and the settings keep what the user set:
    /// the number told is no change of this window, which would go back to the core and come
    /// before the change of the window that made it.
    pub(super) fn channels_changed(&mut self, cx: &mut Context, n: usize) {
        let old = self.model.channel_count();
        if n == old {
            return;
        }
        if self.model.active > n {
            self.activate(cx, n);
        }
        self.close_inspectors_above(cx, n);
        let Some(id) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let Some(root) = cx.get(id) else { return };
        fit_channel_controls(root, &self.config, n, self.model.active, self.images.shown);
        for no in old + 1..=n {
            // (the input lines of another core with more channels)
            if let Some(dir) = &self.inputs {
                super::textbuffers::load_input(root, dir, no);
            }
        }
        for no in (n + 1..=old).rev() {
            self.remove_text_buffer(no);
        }
        self.model.set_channel_count(n);
        let mut c = self.config.clone();
        c.general.channels = n as u32;
        apply_colors(root, &c);
        self.update_channel_images(root);
        root.layout(fonts);
        if n > old {
            super::textbuffers::input_lines_to_caret(root, fonts, n);
        }
        self.journals_of_channels(old, n);
    }
}

/// The settings dialog with every page, the texts, remote
/// commands and sounds forms on theirs, filled with the settings.
pub(super) fn settings_dialog(
    forms: &Forms,
    fonts: &Fonts,
    config: &Config,
    devices: DeviceContext,
    folders: Option<paxcore::DefaultFolders>,
    channels: Option<Vec<(String, String)>>,
    away_greeting: bool,
) -> Option<(Control, SettingsDialog)> {
    // (`live_form` composes the dialog with the texts, remote commands and sounds forms
    // already on their pages)
    let mut dialog = match forms.live_form(settings::FORM, Some(0), fonts) {
        Ok(d) => d,
        Err(e) => {
            crate::log::error(format_args!("settings: {e}"));
            return None;
        }
    };
    let mut d = SettingsDialog::new(config, devices)
        .with_folders(folders)
        .with_monitor_channels(channels)
        .with_away_greeting(away_greeting);
    d.fill(&mut dialog, config);
    Some((dialog, d))
}
