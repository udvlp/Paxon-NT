//! The settings of a core in a process of its own, as it tells them: at the start of the window
//! (after the copy read before the window opened, the ports of the devices as the core has
//! them), after a link that came back, and whenever another window has changed them.

use crate::form_set::Forms;
use crate::specs;
use paxcore::PortId;
use widgets::window::Context;

use super::App;

/// Settings told by the core, waiting to be taken over ([`App::take_core_settings`]).
#[derive(Debug, Default)]
pub(super) struct Told {
    pub(super) settings: String,
    /// The core's port of each device of the settings; None: numbered by their place.
    pub(super) device_numbers: Option<Vec<Option<PortId>>>,
    /// The core refused a change of this window.
    pub(super) refused: bool,
}

impl App {
    /// Asks the core for its settings ([`paxcore::Event::CoreSettings`]).
    pub(super) fn request_core_settings(&mut self) {
        let request = self.new_request();
        self.core.send(paxcore::Command::CoreSettings { request });
    }

    /// The settings the core has told are taken over with what follows from them at once: the
    /// ports of the devices, the console rows and the language of the window if it has none of
    /// its own. They are not given back to the core. The number of channels is the one the core
    /// runs with (`channels_changed`), which it tells itself. After a refused change, which the
    /// core had taken for the time it runs, it runs with the settings that apply again.
    pub(super) fn take_core_settings(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(Told { settings, device_numbers, refused }) = self.core_settings_told.take()
        else {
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
                crate::log::error(format_args!("core settings: {e}"));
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
        let numbers =
            device_numbers.unwrap_or_else(|| (0..count).map(|p| Some(PortId(p))).collect());
        let ports = &mut self.model.ports;
        let devices: Vec<PortId> = numbers.iter().copied().flatten().collect();
        for gone in
            ports.devices.iter().copied().filter(|p| !devices.contains(p)).collect::<Vec<_>>()
        {
            ports.remove(gone);
        }
        let after = devices.iter().map(|p| PortId(p.0 + 1)).max().unwrap_or_default();
        ports.next = after.max(ports.next);
        ports.link = numbers
            .iter()
            .zip(&self.config.devices)
            .filter(|(_, d)| !d.disabled && specs::link_spec(&d.kind).is_some())
            .filter_map(|(p, _)| *p)
            .collect();
        ports.devices = devices;
        // the state came before the settings: what belongs to none of their devices goes
        let running: std::collections::BTreeSet<PortId> = numbers
            .iter()
            .zip(&self.config.devices)
            .filter(|(_, d)| !d.disabled)
            .filter_map(|(p, _)| *p)
            .collect();
        ports.states.retain(|p, _| running.contains(p));
        if refused {
            self.send_settings();
        }
        self.node_devices_changed(cx);
        self.display_changed(cx, &old);
        if old.window_language() != self.config.window_language()
            && let Some(lang) = i18n::Language::from_code(self.config.window_language())
        {
            self.switch_language(forms, cx, lang);
        }
        if let Some(id) = cx.find(crate::forms::main::id::FORM)
            && let Some(root) = cx.get(id)
        {
            self.status_update(root);
        }
    }
}
