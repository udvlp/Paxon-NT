//! The settings dialog and its pages: `fill` puts the program's settings into the pages,
//! `apply` takes them back. The dialog keeps its own copy of what the pages hold while it is
//! open (the data of list items, the sound entries, the devices of the device page).
//!
//! Each page is a type of its own (`Page`) with a table of the controls that show a setting
//! (`bind::Bind`); the dialog fills and applies the pages it has, and gives each the events
//! of its controls. The pages' buttons may open dialogs (`Reply::Show`); the program shows them
//! modally and hands their events to `modal_event` and their end to `modal_closed`.

mod bind;
mod display;
mod extended;
mod files;
mod general;
mod monitor;
mod remote;
mod sounds;
mod texts;

use config::{Color, Config, Experiment, Signal};
use paxcore::PortId;
use std::collections::{BTreeMap, BTreeSet};
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::{Control, Fonts, Rgb, Scale};

pub use self::texts::{text_kind_name, text_kind_names};
pub use crate::controls::{checked, selected, set_checked, set_items, set_text, text};
use crate::device_page::{DeviceClass, DeviceContext, DeviceModal, DeviceOp, DevicePage, PortView};
use crate::dialogs::{self, COLOR_DIALOG, color_id};
use crate::forms::add_device::id as add_dev;
use crate::forms::addon_device::id as addon;
use crate::forms::callsign::id as callsign;
use crate::forms::devices::id as dev;
use crate::forms::display::id as display_ids;
use crate::forms::experiments::id as experiments;
use crate::forms::extended::id as extended_ids;
use crate::forms::general::id as general_ids;
use crate::forms::ipkiss_device::id as ipkiss;
use crate::forms::remote_commands::id as remote_cmds;
use crate::forms::settings::id as settings;
use crate::forms::soundmodem_device::id as soundmodem;
use crate::forms::sounds::id as sound_ids;
use crate::forms::texts::id as text_ids;
use crate::forms::tnc_device::id as tnc;
use crate::sound_scheme::SchemeSound;
use bind::Bind;
use display::DisplayPage;
use extended::ExtendedPage;
use files::FilesPage;
use general::GeneralPage;
use monitor::MonitorPage;
use remote::RemotePage;
use sounds::SoundsPage;
use texts::TextsPage;

/// The console font sizes of the font box, in percent.
pub const FONT_PERCENTS: [u32; 7] = config::CONSOLE_FONT_PERCENTS;

/// The pages the logic refers to: their places in `forms::settings::PAGES`, the one table
/// of the dialog's pages and tabs (a test there keeps these numbers in step with it).
pub const PAGE_GENERAL: usize = 0;
pub const PAGE_DEVICES: usize = 1;
pub const PAGE_DISPLAY: usize = 3;
pub const PAGE_MONITOR: usize = 4;
pub const PAGE_TEXTS: usize = 5;
pub const PAGE_REMOTE: usize = 6;
pub const PAGE_SOUNDS: usize = 7;

/// A colour of the settings as drawn; system colours resolved by `widgets::color::system`.
pub fn rgb(c: Color) -> Rgb {
    match c {
        Color::Rgb(r, g, b) => Rgb::new(r, g, b),
        Color::System(n) => widgets::color::system(n as usize),
    }
}

/// A drawn colour as a colour of the settings.
pub fn setting_color(c: Rgb) -> Color {
    Color::Rgb(c.r(), c.g(), c.b())
}

/// Runs of SSIDs as "a..b", the others separated by ", ".
pub fn ssids_text(ssids: &[u8]) -> String {
    let mut s = String::new();
    let mut run = false;
    for (i, &n) in ssids.iter().enumerate() {
        let next = ssids.get(i + 1).copied();
        if next.is_some_and(|m| n as u16 + 1 == m as u16) {
            if !run {
                run = true;
                s.push_str(&format!("{n}.."));
            }
        } else {
            run = false;
            s.push_str(&n.to_string());
            if next.is_some() {
                s.push_str(", ");
            }
        }
    }
    s
}

/// The links to the station database on the texts, remote and sounds pages.
pub const DATABASE_LINKS: [&str; 3] = [
    crate::forms::text_settings::id::DATABASE_LINK,
    crate::forms::remote_settings::id::DATABASE_LINK,
    crate::forms::sound_settings::id::DATABASE_LINK,
];

/// Whether the dialog has the page with the control `key`: the program's dialog has every
/// page, a form of a single page (the tests, the station window's sounds) only some.
fn has(form: &Control, key: &str) -> bool {
    form.find(key).is_some()
}

/// The tab of page `index` of the dialog; the form itself if it has no such tab (a form of a
/// single page). The samples of the display and the monitor page look up their controls
/// within their own page.
fn page_mut(form: &mut Control, index: usize) -> &mut Control {
    let tab = crate::forms::settings::PAGES[index].1;
    if form.find(tab).is_some() { form.find_mut(tab).expect("found") } else { form }
}

/// How the program opens a dialog: the form of a unit, and the fonts.
pub struct Loader<'a> {
    pub fonts: &'a Fonts,
    pub load: &'a dyn Fn(&str) -> Option<Control>,
}

/// What the dialog wants after an event.
#[derive(Debug)]
pub enum Reply {
    /// Not an event the dialog reacts to.
    Ignored,
    Done,
    /// Show this dialog modally (its end comes to `modal_closed`).
    Show(Box<Control>),
    /// Play this sound file.
    PlayWav(String),
    /// Choose a folder for the edit `edit` (with `title`, starting at the edit's text), then put
    /// it into the edit.
    PickFolder {
        edit: &'static str,
        title: String,
    },
    /// Choose a wave file for the wave edit of the sounds page.
    PickWav,
    /// Choose a sound scheme and hand it to `scheme_loaded`.
    LoadScheme,
    /// Choose a file and save `scheme_sounds` to it.
    SaveScheme,
}

/// The dialog of a page that is open, with what it is about.
#[derive(Clone, Debug)]
enum Pending {
    Device(DeviceModal),
    /// The own call of this row, None for a new one.
    Callsign(Option<usize>),
    /// The colour of this colour button.
    Color(String),
    Experiments,
}

/// The font of consoles and input lines at `percent`: "Paxon" 8×12 scaled, for 75 % "Paxon
/// Small" 8×9, where scaling would lose rows; `modern`: "Paxon Modern" (IBM Plex Mono) in
/// cells of the same width.
pub fn console_font(percent: i64, modern: bool) -> (&'static str, i64) {
    let percent = if (50..=400).contains(&percent) { percent } else { 100 };
    let height = -((12 * percent + 50) / 100);
    match (modern, percent) {
        (true, _) => ("Paxon Modern", height),
        (false, 75) => ("Paxon Small", -9),
        (false, _) => ("Paxon", height),
    }
}

/// The console of a sample: `segments` written into its buffer, the font at `percent` (the
/// modern one if the display page's switch is on).
fn fill_console(
    c: &mut Control,
    segments: &[(u8, String)],
    (percent, modern): (u32, bool),
    palette: &[(usize, Rgb)],
    bg: Rgb,
) {
    let lines = segments.iter().filter(|(_, t)| t.ends_with('\n')).count();
    let mut buf = widgets::console::Buffer::new(200, lines + 1);
    for &(i, colour) in palette {
        buf.palette[i] = colour;
    }
    for (colour, t) in segments {
        buf.text_color = *colour;
        buf.write(&t.replace('\n', "\r\n"));
    }
    let (font, height) = console_font(percent as i64, modern);
    c.font.name = font.into();
    c.font.height = height as i32;
    c.color = bg;
    c.set_console(Some(buf));
}

/// A page of the dialog (all but the device page, which has a dialog of its own:
/// `DevicePage`).
trait Page {
    /// A control of the page: a dialog without it does not have the page.
    fn key(&self) -> &'static str;

    /// The controls that show a setting each.
    fn binds(&self) -> &'static [Bind] {
        &[]
    }

    /// Puts the settings into the page (after the bound controls).
    fn fill(&mut self, _form: &mut Control, _c: &Config) {}

    /// Takes the settings from the page (after the bound controls).
    fn apply(&mut self, _form: &mut Control, _c: &mut Config) {}

    /// A control of the page changed; true if the page reacted.
    fn change(&mut self, _form: &mut Control, _id: &str) -> bool {
        false
    }

    /// A control was clicked: `None` if it is not one of the page's.
    fn click(&mut self, _form: &mut Control, _id: &str) -> Option<Reply> {
        None
    }
}

/// What the dialog keeps while it is open.
#[derive(Clone, Debug)]
pub struct SettingsDialog {
    general: GeneralPage,
    devices: DevicePage,
    files: FilesPage,
    display: DisplayPage,
    monitor: MonitorPage,
    texts: TextsPage,
    remote: RemotePage,
    sounds: SoundsPage,
    extended: ExtendedPage,
    pending: Option<(String, Pending)>,
    /// The computer whose core has these settings; None: this one.
    pub computer: Option<String>,
    /// The custom colours of the colour dialog (\Colors\Custom), kept when it closes with OK.
    pub custom_colors: Vec<Color>,
    /// The custom colour selected in the open colour dialog.
    color_slot: Option<usize>,
    /// The next custom colour that "Hinzufügen" fills without a selected one.
    color_next: usize,
    /// The pages shown so far, by their place: the first look at one focuses its first
    /// control, and a device page never shown applies nothing.
    visited: BTreeSet<usize>,
    /// The page shown.
    page: usize,
    /// The settings as the dialog shows them (as it opened, then as last applied): what the
    /// user changed is what differs from them (CC-21).
    shown: Config,
}

impl SettingsDialog {
    pub fn new(c: &Config, devices: DeviceContext) -> SettingsDialog {
        Self::with_language(c, devices, i18n::language())
    }

    /// [`SettingsDialog::new`] with the program's texts in `language`.
    pub fn with_language(
        c: &Config,
        devices: DeviceContext,
        language: i18n::Language,
    ) -> SettingsDialog {
        SettingsDialog {
            general: GeneralPage::new(c),
            devices: DevicePage::new(&c.devices, devices),
            files: FilesPage { defaults: Some(crate::state::default_folders(None)) },
            display: DisplayPage,
            monitor: MonitorPage::new(c),
            texts: TextsPage::new(c, language),
            remote: RemotePage,
            sounds: SoundsPage::new(c),
            extended: ExtendedPage::new(c),
            pending: None,
            computer: None,
            custom_colors: c.display.custom_colors.clone(),
            color_slot: None,
            color_next: 0,
            visited: Default::default(),
            page: 0,
            shown: c.clone(),
        }
    }

    /// With the folders that empty ones mean on the core's computer (None: not known); without
    /// this those of this computer.
    pub fn with_folders(mut self, defaults: Option<paxcore::DefaultFolders>) -> SettingsDialog {
        self.files.defaults = defaults;
        self
    }

    /// With the radio channels (name and ID) that the filter of the monitor offers; None: the
    /// core has no filter ([`paxcore::CoreLink::filters_monitor`]).
    pub fn with_monitor_channels(
        mut self,
        channels: Option<Vec<(String, String)>>,
    ) -> SettingsDialog {
        self.monitor.channels = channels;
        self
    }

    /// `known`: the core has a greeting for the time without a window
    /// ([`paxcore::CoreLink::greets_away`]).
    pub fn with_away_greeting(mut self, known: bool) -> SettingsDialog {
        if !known {
            self.texts.without_away_greeting();
        }
        self
    }

    /// The pages but the device page, in the order of the tabs.
    fn pages(&mut self) -> [&mut dyn Page; 8] {
        [
            &mut self.general,
            &mut self.files,
            &mut self.display,
            &mut self.monitor,
            &mut self.texts,
            &mut self.remote,
            &mut self.sounds,
            &mut self.extended,
        ]
    }

    /// Notes the page shown now.
    fn note_page(&mut self, form: &Control) {
        if let Some(pc) = form.find(settings::PAGES) {
            self.page = pc.active_page().unwrap_or(0);
            self.visited.insert(self.page);
        }
    }

    /// Shows page `index` (of `forms::settings::PAGES`).
    pub fn show_page(&mut self, form: &mut Control, index: usize) {
        let Some(&(_, tab)) = crate::forms::settings::PAGES.get(index) else { return };
        if let Some(pc) = form.find_mut(settings::PAGES) {
            pc.set_active_page(tab);
        }
        self.change(form, settings::PAGES);
    }

    /// Another page was chosen (`change` of the pages). Shown for the first time, it gives
    /// the control to focus: its first tab stop (Delphi built a page when it was first shown
    /// and focused its first control then).
    pub fn page_change(&mut self, form: &mut Control) -> Option<String> {
        let pc = form.find(settings::PAGES)?;
        let i = pc.active_page().unwrap_or(0);
        let page = pc.children.get(i).map(|p| p.name.clone());
        let first = !self.visited.contains(&i);
        self.change(form, settings::PAGES);
        page.filter(|_| first).and_then(|p| crate::dialogs::first_tab_stop(form, &p))
    }

    /// The device page's state (for the program after applying).
    pub fn devices(&self) -> &DevicePage {
        &self.devices
    }

    /// The device page if it has been shown: only then it is applied.
    pub fn applied_devices(&self) -> Option<&DevicePage> {
        self.visited.contains(&PAGE_DEVICES).then_some(&self.devices)
    }

    /// The devices of the settings `c` as they are now, before the dialog is applied
    /// ([`DevicePage::follow`]).
    pub fn follow_devices(&mut self, form: &mut Control, c: &Config, ctx: DeviceContext) {
        self.devices.follow(form, &c.devices, ctx);
        self.shown.devices = c.devices.clone();
    }

    /// PaxNet as its window has applied it ([`DevicePage::take_node`]).
    pub fn take_node(&mut self, from: &DevicePage) {
        self.devices.take_node(from);
    }

    /// Puts the settings into the pages the dialog has.
    pub fn fill(&mut self, form: &mut Control, c: &Config) {
        self.shown = c.clone();
        self.devices.lending = c.experiment(Experiment::LendPorts);
        if has(form, crate::device_page::LIST) {
            self.devices.fill(form);
        }
        self.note_page(form);
        for page in self.pages() {
            if has(form, page.key()) {
                bind::fill(form, page.binds(), c);
                page.fill(form, c);
            }
        }
    }

    /// Takes the settings as the dialog shows them: what the user changed in it goes over
    /// `c`, which another window may have changed since the dialog showed them (CC-21).
    /// Returns what the device page asks of the core; `devices().ports()` then gives each
    /// device's port.
    pub fn apply(&mut self, form: &mut Control, c: &mut Config) -> Vec<DeviceOp> {
        let mut mine = self.shown.clone();
        let ops = self.apply_all(form, &mut mine);
        *c = config::merge_changes(&self.shown, &mine, c);
        self.shown = mine;
        ops
    }

    /// Every value of the pages into `c`.
    fn apply_all(&mut self, form: &mut Control, c: &mut Config) -> Vec<DeviceOp> {
        // (a device page never shown applies nothing: no device is started anew)
        let ops = if self.visited.contains(&PAGE_DEVICES) && has(form, crate::device_page::LIST) {
            let ops = self.devices.apply(form);
            c.devices = self.devices.devices();
            ops
        } else {
            Vec::new()
        };
        for page in self.pages() {
            if has(form, page.key()) {
                bind::apply(form, page.binds(), c);
                page.apply(form, c);
            }
        }
        // the monitor page's sample shows the colours of the settings
        if has(form, self.display.key()) {
            self.monitor.colors = c.display.colors.clone();
        }
        ops
    }

    /// A control changed; true if the dialog reacted.
    pub fn change(&mut self, form: &mut Control, name: &str) -> bool {
        // the pages, the display page's colours (its own tab control) and the font size
        if matches!(name, settings::PAGES | display_ids::COLOR_PAGES | display_ids::FONT_SIZE) {
            self.note_page(form);
        }
        if name == settings::PAGES {
            DisplayPage::example(form);
            return true;
        }
        // a device's check box: disabled or enabled when the page is applied
        if name == crate::device_page::LIST {
            self.visited.insert(PAGE_DEVICES);
            self.devices.checks_changed(form);
            // ... or another one selected
            self.devices.update_buttons(form);
            return true;
        }
        self.pages().into_iter().any(|page| page.change(form, name))
    }

    /// A row of a list was dragged to another place.
    pub fn row_moved(&mut self, form: &mut Control, name: &str, from: usize, to: usize) {
        if name == crate::device_page::LIST {
            self.visited.insert(PAGE_DEVICES);
            self.devices.move_row(form, from, to);
        }
    }

    /// A control was double-clicked.
    pub fn double_click(&mut self, form: &mut Control, name: &str, loader: &Loader) -> Reply {
        match name {
            crate::device_page::LIST => self.click(form, dev::PROPERTIES, loader),
            general_ids::CALLSIGNS => self.click(form, general_ids::EDIT_CALLSIGN, loader),
            _ => Reply::Ignored,
        }
    }

    fn open(&mut self, pending: Pending, dialog: Control) -> Reply {
        self.pending = Some((dialog.name.clone(), pending));
        Reply::Show(Box::new(dialog))
    }

    fn open_device(&mut self, d: Option<(DeviceModal, Control)>) -> Reply {
        match d {
            Some((m, dialog)) => self.open(Pending::Device(m), dialog),
            None => Reply::Done,
        }
    }

    /// A control was clicked.
    pub fn click(&mut self, form: &mut Control, name: &str, loader: &Loader) -> Reply {
        // the buttons that open dialogs, and those of the device page
        match name {
            general_ids::REMOVE_CALLSIGN => {
                self.general.remove(form);
                return Reply::Done;
            }
            general_ids::ADD_CALLSIGN | general_ids::EDIT_CALLSIGN => {
                let Ok(row) = self.general.row(form, name == general_ids::ADD_CALLSIGN) else {
                    return Reply::Done;
                };
                let Some(dialog) = (loader.load)(callsign::FORM) else {
                    return Reply::Done;
                };
                let dialog = self.general.dialog(row, dialog);
                return self.open(Pending::Callsign(row), dialog);
            }
            dev::ADD | dev::REMOVE | dev::PROPERTIES | dev::UP | dev::DOWN => {
                // a button of the device page: the page is shown
                self.visited.insert(PAGE_DEVICES);
                let d = match name {
                    dev::ADD => self.devices.add_clicked(loader.load, loader.fonts),
                    dev::REMOVE => self.devices.remove_clicked(form, loader.load, loader.fonts),
                    dev::PROPERTIES => self.devices.properties_clicked(form, loader.load),
                    _ => {
                        self.devices.move_selected(form, name == dev::UP);
                        return Reply::Done;
                    }
                };
                return self.open_device(d);
            }
            extended_ids::EXPERIMENTS => {
                let Some(dialog) = (loader.load)(experiments::FORM) else {
                    return Reply::Done;
                };
                let dialog = self.extended.experiments_dialog(
                    dialog,
                    self.devices.lends_ports,
                    self.computer.as_deref(),
                );
                return self.open(Pending::Experiments, dialog);
            }
            dev::LEND => {
                self.visited.insert(PAGE_DEVICES);
                self.devices.lend_clicked(form);
                return Reply::Done;
            }
            n if display::is_color_button(n) => {
                let Some(b) = form.find(n) else {
                    return Reply::Ignored;
                };
                let color = b.color;
                let Some(dialog) = (loader.load)(COLOR_DIALOG) else {
                    return Reply::Done;
                };
                let custom = dialogs::custom_colors(&self.custom_colors);
                let dialog = dialogs::color_dialog(dialog, color, &custom);
                self.color_slot = None;
                return self.open(Pending::Color(n.to_string()), dialog);
            }
            _ => {}
        }
        self.pages().into_iter().find_map(|page| page.click(form, name)).unwrap_or(Reply::Ignored)
    }

    /// Whether `form` is a dialog the settings opened and wait for.
    pub fn owns_modal(&self, form: &str) -> bool {
        self.pending.as_ref().is_some_and(|(n, _)| n == form)
    }

    /// The kind of the device whose settings the open dialog `form` has.
    pub fn device_open(&self, form: &str) -> Option<DeviceClass> {
        match &self.pending {
            Some((open, Pending::Device(DeviceModal::Properties(i)))) if open == form => {
                self.devices.class(*i)
            }
            _ => None,
        }
    }

    /// The port of the soundmodem whose dialog is open, if it runs.
    pub fn soundmodem_open(&self) -> Option<PortId> {
        match &self.pending {
            Some((form, Pending::Device(DeviceModal::Properties(i))))
                if form == soundmodem::FORM =>
            {
                self.devices.soundmodem_port(*i)
            }
            _ => None,
        }
    }

    /// The ports of the soundmodems the device page shows, while it is the page shown.
    pub fn soundmodems_shown(&self) -> Vec<PortId> {
        if self.page == PAGE_DEVICES { self.devices.soundmodems() } else { Vec::new() }
    }

    /// An event of an open dialog of the settings; `Some(result)` closes it.
    pub fn modal_event(&mut self, dialog: &mut Control, event: &Event) -> Option<DialogResult> {
        match (dialog.name.as_str(), event) {
            // a double click on a device kind adds it
            (add_dev::FORM, Event::DoubleClick(n)) if n == add_dev::KINDS => {
                return Some(DialogResult::Ok);
            }
            (add_dev::FORM, Event::Change(n)) if n == add_dev::KINDS => {
                if let Some((_, Pending::Device(DeviceModal::Add(offers)))) = &self.pending {
                    self.devices.add_kind_changed(offers, dialog)
                }
            }
            (soundmodem::FORM | addon::FORM, Event::Change(n)) if n == soundmodem::PTT => {
                self.devices.soundmodem_ptt_changed(dialog)
            }
            (soundmodem::FORM, Event::Change(n)) if n == soundmodem::MODE => {
                crate::device_page::soundmodem_mode_changed(dialog)
            }
            (addon::FORM, Event::Change(_)) => {
                if let Some((_, Pending::Device(DeviceModal::Properties(i)))) = &self.pending {
                    self.devices.addon_changed(*i, dialog)
                }
            }
            (tnc::FORM, Event::Change(n)) if n == tnc::PORT => {
                if let Some((_, Pending::Device(DeviceModal::Properties(i)))) = &self.pending {
                    self.devices.tnc_port_changed(*i, dialog)
                }
            }
            (tnc::FORM, Event::Change(n)) if n == tnc::CHECKSUM => {
                crate::device_page::kiss_checksum_changed(dialog)
            }
            (tnc::FORM, Event::Change(n)) if n == tnc::TEMPLATE => {
                crate::device_page::kiss_template_changed(dialog)
            }
            (ipkiss::FORM, Event::Change(n)) if n == ipkiss::TRANSPORT => {
                crate::device_page::ipkiss_transport_changed(dialog)
            }
            (tnc::FORM, Event::Click(n)) if n == tnc::FILL_IN => {
                crate::device_page::fill_in_kiss_template(dialog)
            }
            (callsign::FORM, Event::Change(n)) if n == callsign::CALL => {
                dialogs::callsign_edit_change(dialog)
            }
            (callsign::FORM, Event::Click(n)) => match n.as_str() {
                callsign::ALL => dialogs::callsign_all(dialog, true),
                callsign::NONE => dialogs::callsign_all(dialog, false),
                n if callsign::SSID_BOXES.contains(&n) => dialogs::callsign_check_ok(dialog),
                _ => {}
            },
            (COLOR_DIALOG, Event::Change(n))
                if [color_id::RED, color_id::GREEN, color_id::BLUE].contains(&n.as_str()) =>
            {
                dialogs::color_dialog_numbers_changed(dialog)
            }
            (COLOR_DIALOG, Event::Click(n)) => {
                if let Some(i) =
                    n.strip_prefix(color_id::CUSTOM_PREFIX).and_then(|i| i.parse().ok())
                {
                    self.color_slot = Some(i);
                }
                if n.starts_with(color_id::BASE_PREFIX) || n.starts_with(color_id::CUSTOM_PREFIX) {
                    if let Some(c) = dialog.find(n).map(|b| b.color) {
                        dialogs::color_dialog_show(dialog, c);
                    }
                } else if n == color_id::ADD_CUSTOM {
                    let slot = self.color_slot.unwrap_or_else(|| {
                        let s = self.color_next;
                        self.color_next = (s + 1) % dialogs::CUSTOM_COLORS;
                        s
                    });
                    let c = dialogs::color_dialog_color(dialog);
                    if let Some(b) = dialog.find_mut(&color_id::custom(slot)) {
                        b.color = c;
                    }
                }
            }
            _ => {}
        }
        None
    }

    /// A dialog of the settings has closed with `result`; `form` is the settings dialog. The
    /// reply may show the next dialog.
    pub fn modal_closed(
        &mut self,
        form: &mut Control,
        dialog: &Control,
        result: DialogResult,
        loader: &Loader,
    ) -> Reply {
        if !self.owns_modal(&dialog.name) {
            return Reply::Ignored;
        }
        let Some((_, pending)) = self.pending.take() else {
            return Reply::Ignored;
        };
        let ok = result == DialogResult::Ok;
        match pending {
            Pending::Device(m) => match m {
                DeviceModal::Add(offers) => {
                    let next = self.devices.add_closed(
                        form,
                        &offers,
                        dialog,
                        ok,
                        loader.load,
                        loader.fonts,
                    );
                    return self.open_device(next);
                }
                DeviceModal::Remove(i) => self.devices.remove_closed(form, i, result),
                DeviceModal::Properties(i) => self.devices.properties_closed(form, i, dialog, ok),
                DeviceModal::Message => {}
            },
            Pending::Callsign(row) => {
                if ok {
                    self.general.closed(form, row, dialog);
                }
            }
            Pending::Experiments => {
                if ok {
                    // (the dialog shows at once what they bring, and what goes with them)
                    let c = self.extended.experiments_closed(dialog);
                    if has(form, crate::device_page::LIST) {
                        let on = c.experiment(Experiment::LendPorts);
                        if !on {
                            // (what goes is applied, also with a device page never shown)
                            self.visited.insert(PAGE_DEVICES);
                        }
                        self.devices.offer_lending(form, on);
                    }
                }
            }
            Pending::Color(button) => {
                if ok {
                    let c = dialogs::color_dialog_color(dialog);
                    self.custom_colors = dialogs::color_dialog_custom(dialog);
                    DisplayPage::color_chosen(form, &button, c);
                }
            }
        }
        Reply::Done
    }

    /// A port's state changed while the dialog is open (the device page shows it).
    pub fn port_status(&mut self, form: &mut Control, port: paxcore::PortId, view: PortView) {
        self.devices.port_status(form, port, view);
    }

    /// The calibrations that run now ([`DevicePage::set_calibrations`]).
    pub fn set_calibrations(
        &mut self,
        form: &mut Control,
        now: &BTreeMap<paxcore::PortId, portable::time::Instant>,
    ) {
        self.devices.set_calibrations(form, now);
    }

    /// The devices of the computer of the core, for the device dialogs opened from now on.
    pub fn set_hardware(&mut self, form: Option<&mut Control>, hardware: paxcore::Hardware) {
        self.devices.set_hardware(form, hardware);
    }

    /// Its serial ports alone, as [`SettingsDialog::set_hardware`].
    pub fn set_serial_ports(&mut self, ports: Vec<String>) {
        self.devices.set_serial_ports(ports);
    }

    /// The open dialog of a device that lists devices of the computer, and its device.
    fn listing(&self) -> Option<(&str, usize)> {
        match &self.pending {
            Some((form, Pending::Device(DeviceModal::Properties(i)))) => Some((form, *i)),
            _ => None,
        }
    }

    /// The name of the open dialog of a device that lists serial ports, sound cards or modems.
    pub fn ports_dialog(&self) -> Option<&str> {
        let lists = |i| self.devices.lists_ports(i) || self.devices.lists_cards(i);
        self.listing().filter(|(_, i)| lists(*i)).map(|(form, _)| form)
    }

    /// Whether the open dialog of a device lists serial ports, and whether sound cards or modems.
    pub fn dialog_lists(&self) -> (bool, bool) {
        let Some((_, i)) = self.listing() else { return (false, false) };
        (self.devices.lists_ports(i), self.devices.lists_cards(i))
    }

    /// `dialog`, that of [`SettingsDialog::ports_dialog`], lists the devices as they are now.
    pub fn update_ports(&self, dialog: &mut Control) {
        if let Some((_, Pending::Device(DeviceModal::Properties(i)))) = &self.pending {
            self.devices.update_ports(*i, dialog);
        }
    }

    /// The console rows entered, if they differ from the settings (the program asks before
    /// applying them).
    pub fn rows_changed(&self, form: &Control, c: &Config) -> Option<u32> {
        GeneralPage::rows_changed(form, c)
    }

    /// The new console rows were declined: the rows of the settings again.
    pub fn keep_rows(&self, form: &mut Control, c: &Config) {
        GeneralPage::keep_rows(form, c);
    }

    /// A sound scheme was read: an event the scheme has takes its sound, the others become
    /// silent. The announcements stay (a scheme has none).
    pub fn scheme_loaded(&mut self, form: &mut Control, scheme: &BTreeMap<u8, SchemeSound>) {
        self.sounds.scheme_loaded(form, scheme);
    }

    /// The sounds to save as a scheme, every event in the settings.
    pub fn scheme_sounds(&mut self, form: &mut Control) -> Vec<(u8, SchemeSound)> {
        self.sounds.scheme_sounds(form)
    }

    /// The sounds page shows the sound `s` (the wave file `wav`).
    pub fn show_signal(form: &mut Control, s: Signal, wav: &str) {
        SoundsPage::show_signal(form, s, wav);
    }

    /// The wave file controls of the sounds page are enabled for a wave sound only.
    pub fn sound_radio_click(form: &mut Control) {
        SoundsPage::radio_click(form);
    }
}

/// The controls of the form `sub` go onto the page `tab`, 6 pixels in, the form sized to the
/// page less 12 by `less_h` pixels. Returns the page.
pub fn embed_form<'a>(
    form: &'a mut Control,
    tab: &str,
    mut sub: Control,
    less_h: i32,
    fonts: &Fonts,
) -> Option<&'a mut Control> {
    let page = form.find_mut(tab)?;
    sub.set_size(page.rect.w - 12, page.rect.h - less_h, fonts);
    for mut c in sub.children {
        c.rect.x += 6;
        c.rect.y += 6;
        page.children.push(c);
    }
    Some(page)
}

/// The controls of the texts form go onto the page `tab` (see [`embed_form`], 51 pixels less):
/// a taller memo in the console font, no check box for the default text.
pub fn embed_texts(form: &mut Control, tab: &str, texts: Control, fonts: &Fonts) -> bool {
    let Some(page) = embed_form(form, tab, texts, 51, fonts) else {
        return false;
    };
    if let Some(m) = page.find_mut(text_ids::TEXT) {
        m.rect.h += 19;
        m.font.name = "Paxon".into();
        m.font.height = -12;
    }
    if let Some(c) = page.find_mut(text_ids::DEFAULT_TEXT_FIRST) {
        c.visible = false;
    }
    page.layout(fonts);
    true
}

/// The forms that go onto pages of the dialog besides the page forms: the texts, the remote
/// commands and the sounds, each loaded by `load` (one that does not load is left out).
pub fn embed_extras(dialog: &mut Control, load: &dyn Fn(&str) -> Option<Control>, fonts: &Fonts) {
    let tab = |page: usize| crate::forms::settings::PAGES[page].1;
    if let Some(texts) = load(text_ids::FORM) {
        embed_texts(dialog, tab(PAGE_TEXTS), texts, fonts);
    }
    for (unit, page) in [(remote_cmds::FORM, PAGE_REMOTE), (sound_ids::FORM, PAGE_SOUNDS)] {
        if let Some(mut sub) = load(unit) {
            // the check box for a sound of its own is the station database's: hidden here
            // as in Paxon 3, where it would lie over the group box's caption
            if let Some(c) = sub.find_mut(sound_ids::OWN_SOUND) {
                c.visible = false;
            }
            if let Some(p) = embed_form(dialog, tab(page), sub, 51, fonts) {
                p.layout(fonts);
            }
        }
    }
}

/// The settings dialog as the program opens it, with the texts of `lang`: every page on its
/// tab, the first one shown, and the forms of [`embed_extras`].
pub fn compose(lang: i18n::Language, fonts: &Fonts) -> Control {
    use crate::forms::settings::{self as layout, PAGES};
    let mut dialog = layout::build(lang, fonts);
    for (sub, tab) in PAGES {
        let build = crate::forms::by_name(sub).expect("page forms are registered");
        dialog.embed(tab, build(lang, fonts), fonts);
    }
    if let Some(pc) = dialog.find_mut(settings::PAGES) {
        pc.set_active_page(PAGES[0].1);
    }
    let load = |unit: &str| crate::forms::by_name(unit).map(|build| build(lang, fonts));
    embed_extras(&mut dialog, &load, fonts);
    fit_tabs(&mut dialog, fonts);
    dialog
}

/// Room after the last tab: the active tab is drawn 2 px wider on each side, and a row that
/// ends at the frame looks cramped.
const TAB_ROW_ROOM: i32 = 8;

/// Widens the dialog until its tabs fit in one row with [`TAB_ROW_ROOM`] to spare, should a
/// text need more than the dialog has (French and Dutch do). The widest of the common display
/// scales counts: the dialog keeps its size on a display of another one.
pub(crate) fn fit_tabs(dialog: &mut Control, fonts: &Fonts) {
    let Some(pc) = dialog.find(settings::PAGES) else { return };
    let right =
        |dpi| pc.tab_rects(fonts.at(Scale::from_dpi(dpi))).iter().map(|(_, r)| r.right()).max();
    let need =
        [96, 120, 144, 168, 192, 240, 288, 384].into_iter().filter_map(right).max().unwrap_or(0);
    let dx = need + TAB_ROW_ROOM - pc.rect.w;
    if dx <= 0 {
        return;
    }
    let (w, h) = (dialog.rect.w, dialog.rect.h);
    dialog.set_size(w + dx, h, fonts);
    if let Some(window) = dialog.window_mut() {
        window.min_width += dx;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::display::id as display;
    use crate::forms::extended::id as extended;
    use crate::forms::files::id as files;
    use crate::forms::general::id as general;
    use crate::forms::monitor::id as monitor;
    use crate::forms::sounds::id as sounds;
    use crate::forms::texts::id as texts;
    use config::Announcement;
    use config::IncomingConnect;
    use config::MyCall;
    use services::sounds::SoundEvent;
    use widgets::lists;

    /// The names the logic binds are those of the dialog: filling it, a click or change of
    /// each of its controls and applying it reach no missing control (the helpers of
    /// `controls` stop a debug build at one).
    #[test]
    fn every_bound_id_exists() {
        let fonts = Fonts::new(None, &[]);
        let loader = Loader { fonts: &fonts, load: &no_forms };
        for lang in i18n::Language::ALL {
            let mut c = config();
            let mut f = compose(lang, &fonts);
            let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
            d.fill(&mut f, &c);
            let mut names = Vec::new();
            fn walk(c: &Control, names: &mut Vec<String>) {
                names.push(c.name.clone());
                c.children.iter().for_each(|k| walk(k, names));
            }
            walk(&f, &mut names);
            for name in &names {
                d.change(&mut f, name);
                // the sound and folder pickers come back as replies, nothing opens here
                let _ = d.click(&mut f, name, &loader);
            }
            d.apply(&mut f, &mut c);
        }
    }

    /// A wider dialog widens what its pages anchor on both sides and moves what they anchor
    /// on the right, on every page (also those not shown).
    #[test]
    fn the_pages_follow_a_wider_dialog() {
        let fonts = Fonts::new(None, &[]);
        let mut f = compose(i18n::Language::German, &fonts);
        let rect = |f: &Control, name: &str| f.find(name).unwrap().rect;
        let names = [files::FOLDERS_GROUP, general::CALLSIGNS, general::IO_GROUP, texts::TEXT];
        let before = names.map(|n| rect(&f, n));
        let (w, h) = (f.rect.w, f.rect.h);
        f.set_size(w + 60, h, &fonts);
        let after = names.map(|n| rect(&f, n));
        assert_eq!(after[0].w, before[0].w + 60);
        assert_eq!(after[1].w, before[1].w + 60);
        assert_eq!((after[2].x, after[2].w), (before[2].x + 60, before[2].w));
        assert_eq!(after[3].w, before[3].w + 60);
    }

    /// Every page's key and every control of its table are controls of the dialog.
    #[test]
    fn every_bind_names_a_control_of_the_dialog() {
        let fonts = Fonts::new(None, &[]);
        let f = compose(i18n::Language::German, &fonts);
        let mut d = SettingsDialog::new(&config(), DeviceContext::numbered(0));
        for page in d.pages() {
            assert!(has(&f, page.key()), "{}", page.key());
            for id in page.binds().iter().flat_map(Bind::ids) {
                assert!(has(&f, id), "{id}");
            }
        }
    }

    /// Every control of the composed dialog has a name of its own (but the known ones): the
    /// logic finds each one from the dialog, whatever page it is on.
    #[test]
    fn names_in_the_composed_dialog_are_unique() {
        let fonts = Fonts::new(None, &[]);
        for lang in i18n::Language::ALL {
            let dialog = compose(lang, &fonts);
            let mut seen = std::collections::BTreeMap::new();
            fn walk(c: &Control, seen: &mut BTreeMap<String, usize>) {
                *seen.entry(c.name.to_lowercase()).or_default() += 1;
                c.children.iter().for_each(|k| walk(k, seen));
            }
            walk(&dialog, &mut seen);
            let twice: Vec<&str> =
                seen.iter().filter(|(_, n)| **n > 1).map(|(name, _)| name.as_str()).collect();
            assert_eq!(twice, Vec::<&str>::new(), "{lang:?}");
        }
    }

    #[test]
    fn console_font_of_each_percentage() {
        let fonts: Vec<_> =
            [75, 100, 125, 150, 200, 250, 300].map(|p| console_font(p, false)).into();
        assert_eq!(
            fonts,
            [
                ("Paxon Small", -9),
                ("Paxon", -12),
                ("Paxon", -15),
                ("Paxon", -18),
                ("Paxon", -24),
                ("Paxon", -30),
                ("Paxon", -36)
            ]
        );
        assert_eq!(console_font(0, false), ("Paxon", -12));
        // the modern font scales at 75 % too
        assert_eq!(console_font(75, true), ("Paxon Modern", -9));
        assert_eq!(console_font(125, true), ("Paxon Modern", -15));
    }

    #[test]
    fn text_kinds_from_the_resourcestrings() {
        let names = text_kind_names();
        assert_eq!(names.len(), 15);
        assert_eq!(names[..2], ["Begrüßung", "Begrüßung (abwesend)"]);
        assert_eq!(names[5], "Textbaustein 1 (Strg+1)");
        // Ctrl+0 is the font's 100 %
        assert_eq!(names[14], "Textbaustein 10");
    }

    /// The dialog as the program opens it.
    fn form() -> Control {
        compose(i18n::Language::German, &Fonts::new(None, &[]))
    }

    fn config() -> Config {
        let mut c = Config {
            my_calls: vec![
                MyCall { call: "DG1FAZ".into(), ssids: vec![0, 1, 2, 3, 7] },
                MyCall { call: "DL0XYZ".into(), ssids: vec![5] },
            ],
            ..Config::default()
        };
        c.general.channels = 6;
        c.general.incoming_connects = IncomingConnect::Busy;
        c.display.font_percent = 150;
        c.files.receive = r"C:\Empfang\".into();
        c.texts.news = "Neu\nZweite Zeile\n".into();
        c.monitor.information = false;
        c
    }

    fn no_forms(_: &str) -> Option<Control> {
        None
    }

    #[test]
    fn ssids_as_in_delphi() {
        assert_eq!(ssids_text(&[0]), "0");
        assert_eq!(ssids_text(&[0, 1, 2, 3, 7]), "0..3, 7");
        assert_eq!(ssids_text(&[1, 3, 4, 9, 10]), "1, 3..4, 9..10");
    }

    #[test]
    fn dialog_shows_the_settings() {
        let c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        let lv = f.find_list(general::CALLSIGNS).unwrap();
        assert_eq!(lv.rows.len(), 2);
        assert_eq!(lv.rows[0].cells, ["DG1FAZ", "0..3, 7"]);
        // no "own sound" over the group box's caption: that is the station database's
        assert!(!f.find(sound_ids::OWN_SOUND).unwrap().visible);
        assert_eq!(selected(&f, general::INCOMING), Some(2));
        assert_eq!(text(&f, general::CHANNELS).as_deref(), Some("6"));
        assert_eq!(text(&f, files::RECEIVE_FOLDER).as_deref(), Some(r"C:\Empfang"));
        // automatic reception: always (the default), of three choices
        assert_eq!(selected(&f, files::AUTO_RECEIVE), Some(0));
        assert_eq!(crate::controls::items(&f, files::AUTO_RECEIVE).len(), 3);
        assert_eq!(selected(&f, display::FONT_SIZE), Some(3));
        // the modern font by default, in the sample too
        assert_eq!(checked(&f, display::MODERN_FONT), Some(true));
        assert_eq!(f.find(display::EXAMPLE).unwrap().font.name, "Paxon Modern");
        assert_eq!(
            f.find(display::OUTPUT_RECEIVED).unwrap().color,
            rgb(c.display.colors.output_received)
        );
        // information off: its content cannot be chosen
        assert!(!f.find(monitor::INFORMATION_CONTENT).unwrap().enabled);
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some("\nHallo %n...\n"));
        // every remote command, with its help
        let lv = f.find_list(remote_cmds::COMMANDS).unwrap();
        assert_eq!(lv.rows.len(), services::remote::COMMANDS.len());
    }

    #[test]
    fn dialog_changes_the_settings() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        let fonts = Fonts::new(None, &[]);
        let loader = Loader { fonts: &fonts, load: &no_forms };
        d.fill(&mut f, &c);
        // the second call goes
        let lv = f.find_list_mut(general::CALLSIGNS).unwrap();
        lists::select_row(lv, Some(1));
        assert!(matches!(d.click(&mut f, general::REMOVE_CALLSIGN, &loader), Reply::Done));
        // other values typed in
        set_text(&mut f, general::CHANNELS, "99");
        set_text(&mut f, general::LINES, "abc");
        set_checked(&mut f, general::LOCAL_ECHO, true);
        set_checked(&mut f, extended::PGP_SIMPLE_OUTPUT, false);
        f.find_mut(display::FONT_SIZE).unwrap().set_selected(Some(0));
        // Paxon's own font again: the sample shows it at once
        set_checked(&mut f, display::MODERN_FONT, false);
        assert!(matches!(d.click(&mut f, display::MODERN_FONT, &loader), Reply::Done));
        assert_eq!(f.find(display::EXAMPLE).unwrap().font.name, "Paxon Small");
        f.find_mut(general::INCOMING).unwrap().set_selected(Some(1));
        f.find_mut(files::AUTO_RECEIVE).unwrap().set_selected(Some(1));
        set_text(&mut f, files::REMOTE_FOLDER, "  ");
        // 7Plus parts not joined: deleting them is no choice
        assert!(f.find(files::DELETE_7PLUS_PARTS).unwrap().enabled);
        set_checked(&mut f, files::DECODE_7PLUS, false);
        assert!(matches!(d.click(&mut f, files::DECODE_7PLUS, &loader), Reply::Done));
        assert!(!f.find(files::DELETE_7PLUS_PARTS).unwrap().enabled);
        // a relative folder is not taken
        set_text(&mut f, files::RECEIVE_FOLDER, "Empfang");
        // a text changed, then another kind chosen and changed
        set_text(&mut f, texts::TEXT, "Hallo\nWelt\n");
        f.find_mut(texts::TEXT_KIND).unwrap().set_selected(Some(4));
        assert!(d.change(&mut f, texts::TEXT_KIND));
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some("Neu\nZweite Zeile\n"));
        set_text(&mut f, texts::TEXT, "Nichts Neues");
        // the monitor colours back to the defaults
        f.find_mut(display::MONITOR_BACKGROUND).unwrap().color = Rgb::new(1, 2, 3);
        assert!(matches!(d.click(&mut f, display::MONITOR_DEFAULTS, &loader), Reply::Done));
        let receive = c.files.receive.clone();
        assert!(d.apply(&mut f, &mut c).is_empty());
        assert_eq!(c.my_calls.len(), 1);
        assert_eq!(c.general.channels, 40);
        // no number: the setting stays
        assert_eq!(c.general.console_rows, 1250);
        assert!(c.general.local_echo);
        assert!(c.extended.pgp.detailed_output);
        assert_eq!(c.display.font_percent, 75);
        assert!(!c.display.modern_font);
        assert_eq!(c.general.incoming_connects, IncomingConnect::Ignore);
        assert_eq!(c.files.remote, "");
        assert_eq!(c.files.receive, receive);
        assert_eq!(c.files.auto_receive, config::AutoReceive::NotBoxOrDigi);
        assert!(!c.files.decode_7plus);
        assert!(c.files.delete_7plus_parts);
        assert_eq!(c.texts.greeting.as_deref(), Some("Hallo\nWelt\n"));
        // the end was not touched: it stays the program's
        assert_eq!(c.texts.end, None);
        assert_eq!(c.texts.news, "Nichts Neues");
        assert_eq!(c.display.colors, config::Colors::default());
    }

    /// The greeting for the time without a window: empty until set, not offered for a core of
    /// before, whose settings keep it.
    #[test]
    fn the_greeting_without_a_window() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        f.find_mut(texts::TEXT_KIND).unwrap().set_selected(Some(1));
        d.change(&mut f, texts::TEXT_KIND);
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some(""));
        set_text(&mut f, texts::TEXT, "Bis später\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.away_greeting, "Bis später\n");
        assert_eq!(c.texts.greeting, None);

        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0)).with_away_greeting(false);
        d.fill(&mut f, &c);
        f.find_mut(texts::TEXT_KIND).unwrap().set_selected(Some(1));
        d.change(&mut f, texts::TEXT_KIND);
        set_text(&mut f, texts::TEXT, "73\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.end.as_deref(), Some("73\n"));
        assert_eq!(c.texts.away_greeting, "Bis später\n");
    }

    /// The greeting shown for settings without one is the program's; OK does not make it the
    /// user's, so that it follows the language. A text typed in is kept, also an empty one.
    #[test]
    fn the_programs_greeting_is_not_written_back() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some("\nHallo %n...\n"));
        assert!(d.apply(&mut f, &mut c).is_empty());
        assert_eq!((c.texts.greeting.as_deref(), c.texts.end.as_deref()), (None, None));
        assert_eq!(c.texts.news, "Neu\nZweite Zeile\n");

        set_text(&mut f, texts::TEXT, "");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some(""));
        set_text(&mut f, texts::TEXT, "Moin %n\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("Moin %n\n"));
        // the program's text typed in again is the program's again
        set_text(&mut f, texts::TEXT, "\nHallo %n...\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting, None);

        // a greeting kept by an earlier version in another language stays as it is
        c.texts.greeting = Some("\nHello %n...\n".into());
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some("\nHello %n...\n"));
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("\nHello %n...\n"));
    }

    /// The dialog knows the program's greeting in the language it was opened with: OK takes
    /// the text it showed as the program's, whatever the language is by then.
    #[test]
    fn the_dialog_keeps_the_language_it_was_opened_with() {
        let mut c = config();
        let mut f = form();
        // (the language of the tests is German)
        let english = i18n::Language::English;
        let mut d = SettingsDialog::with_language(&c, DeviceContext::numbered(0), english);
        d.fill(&mut f, &c);
        assert_eq!(text(&f, text_ids::TEXT).as_deref(), Some("\nHello %n...\n"));
        d.apply(&mut f, &mut c);
        assert_eq!((c.texts.greeting.as_deref(), c.texts.end.as_deref()), (None, None));
        // the greeting of another language is a text of the user's
        set_text(&mut f, texts::TEXT, "\nHallo %n...\n");
        d.apply(&mut f, &mut c);
        assert_eq!(c.texts.greeting.as_deref(), Some("\nHallo %n...\n"));
    }

    /// OK or Apply keeps the sound chosen for the event that is shown, without choosing
    /// another event first.
    #[test]
    fn sound_of_the_shown_event_is_applied() {
        let mut c = Config::default();
        let fonts = Fonts::new(None, &[]);
        let mut f = crate::forms::sounds::build(i18n::Language::German, &fonts);
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        assert_eq!(selected(&f, sounds::EVENT), Some(0));
        SettingsDialog::show_signal(&mut f, Signal::Wave, "ring.wav");
        d.apply(&mut f, &mut c);
        let s = &c.sounds[&SoundEvent::ALL[0]];
        assert_eq!((s.signal, s.wav_file.as_str()), (Signal::Wave, "ring.wav"));
        assert_eq!(checked(&f, sounds::SOUND_WAVE), Some(true));
        assert_eq!(text(&f, sounds::WAVE_FILE).as_deref(), Some("ring.wav"));
        // a second apply changes nothing
        d.apply(&mut f, &mut c);
        assert_eq!(c.sounds[&SoundEvent::ALL[0]].signal, Signal::Wave);
    }

    /// The announcement, which no control shows and a scheme does not have, stays as stored
    /// through loading a scheme and applying.
    #[test]
    fn the_announcement_stays_as_stored() {
        let mut c = Config::default();
        let key = SoundEvent::ALL[0];
        c.sounds.entry(key).or_default().announcement = Announcement::Voice;
        let fonts = Fonts::new(None, &[]);
        let mut f = crate::forms::sounds::build(i18n::Language::German, &fonts);
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        d.scheme_loaded(&mut f, &BTreeMap::new());
        d.apply(&mut f, &mut c);
        assert_eq!(c.sounds[&key].announcement, Announcement::Voice);
    }

    /// A relative folder is not taken; the field shows the folder in effect again.
    #[test]
    fn relative_folder_is_replaced_by_the_one_in_effect() {
        let mut c = config();
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        let shown = text(&f, files::RECEIVE_FOLDER).unwrap();
        let default = text(&f, files::REMOTE_FOLDER).unwrap();
        set_text(&mut f, files::RECEIVE_FOLDER, "Empfang");
        set_text(&mut f, files::REMOTE_FOLDER, r"..\Remote");
        let before = c.files.clone();
        d.apply(&mut f, &mut c);
        assert_eq!(c.files, before);
        assert_eq!(text(&f, files::RECEIVE_FOLDER), Some(shown));
        assert_eq!(text(&f, files::REMOTE_FOLDER), Some(default));
    }

    /// The root of a disk is shown as it is and stays the folder.
    #[test]
    fn the_root_folder_stays() {
        for root in ["/", r"D:\"] {
            let mut c = config();
            c.files.remote = root.into();
            let mut f = form();
            let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
            d.fill(&mut f, &c);
            assert_eq!(text(&f, files::REMOTE_FOLDER).as_deref(), Some(root));
            d.apply(&mut f, &mut c);
            assert_eq!(c.files.remote, root);
        }
    }

    /// A number field left empty changes nothing and shows the number again; it does not mean
    /// the lowest one.
    #[test]
    fn an_empty_number_stays_as_it_was() {
        let mut c = config();
        (c.general.channels, c.general.console_rows) = (7, 2000);
        let mut f = form();
        let mut d = SettingsDialog::new(&c, DeviceContext::numbered(0));
        d.fill(&mut f, &c);
        for name in [general::CHANNELS, general::LINES] {
            set_text(&mut f, name, "");
        }
        assert_eq!(d.rows_changed(&f, &c), None);
        d.apply(&mut f, &mut c);
        assert_eq!((c.general.channels, c.general.console_rows), (7, 2000));
        assert_eq!(text(&f, general::CHANNELS).as_deref(), Some("7"));
        assert_eq!(text(&f, general::LINES).as_deref(), Some("2000"));
    }
}
