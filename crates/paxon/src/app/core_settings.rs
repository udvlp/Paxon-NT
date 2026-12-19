//! The settings of a core in a process of its own, as it tells them: at the start of the window
//! (after the copy read before the window opened, the ports of the devices as the core has
//! them), after a link that came back, and whenever another window has changed them.

use paxon::form_set::Forms;
use paxon::setup;
use widgets::window::Context;

use super::App;

/// Settings told by the core, waiting to be taken over ([`App::take_core_settings`]).
#[derive(Debug, Default)]
pub(super) struct Told {
    pub(super) settings: String,
    /// The core's port of each device of the settings; None: numbered by their place.
    pub(super) device_numbers: Option<Vec<Option<u32>>>,
}

impl App {
    /// Asks a core of its own for its settings ([`paxcore::Event::CoreSettings`]).
    pub(super) fn request_core_settings(&mut self) {
        if self.core.separate() {
            let request = self.new_request();
            self.core.send(paxcore::Command::CoreSettings { request });
        }
    }

    /// The settings the core has told are taken over with what follows from them at once: the
    /// number of channels, the ports of the devices, the console rows and the language of the
    /// window if it has none of its own. They are not given back to the core.
    pub(super) fn take_core_settings(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(Told { settings, device_numbers }) = self.core_settings_told.take() else {
            return;
        };
        if settings.is_empty() {
            return;
        }
        // the base of the next change: the core's own text (CC-18)
        self.core_base = Some(config::revision(&settings));
        let config = match self.config.with_core_settings(&settings) {
            Ok(l) => l.value,
            Err(e) => {
                paxon::log::error(format_args!("core settings: {e}"));
                return;
            }
        };
        let old = std::mem::replace(&mut self.config, config);
        // what was last saved has the core's part as the core has it now: `persist` does not
        // send it back
        let saved = self.saved.take().unwrap_or_else(|| old.clone());
        self.saved = Some(saved.with_core_settings(&settings).map(|l| l.value).unwrap_or(saved));
        // the devices' ports
        let count = self.config.devices.len() as u32;
        let numbers = device_numbers.unwrap_or_else(|| (0..count).map(Some).collect());
        let ports = &mut self.model.ports;
        let devices: Vec<u32> = numbers.iter().copied().flatten().collect();
        for gone in
            ports.devices.iter().copied().filter(|p| !devices.contains(p)).collect::<Vec<_>>()
        {
            ports.remove(gone);
        }
        ports.next = devices.iter().map(|p| p + 1).max().unwrap_or(0).max(ports.next);
        ports.link = numbers
            .iter()
            .zip(&self.config.devices)
            .filter(|(_, d)| !d.disabled && setup::link_spec(&d.kind).is_some())
            .filter_map(|(p, _)| *p)
            .collect();
        ports.devices = devices;
        let channels = self.config.general.channels as usize;
        if channels != self.model.channel_count() {
            self.channels_changed(cx, channels);
        }
        self.display_changed(cx, &old);
        if old.window_language() != self.config.window_language()
            && let Some(lang) = i18n::Language::from_code(self.config.window_language())
        {
            self.switch_language(forms, cx, lang);
        }
        if let Some(id) = cx.find(paxon::forms::main::id::FORM)
            && let Some(root) = cx.get(id)
        {
            self.status_update(root);
        }
    }
}
