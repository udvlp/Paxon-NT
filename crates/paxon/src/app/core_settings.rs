//! The settings of a core in a process of its own, as it tells them: at the start of the window
//! (after the copy read before the window opened, the ports of the devices as the core has
//! them), after a link that came back, and whenever another window has changed them.

use crate::device_page::{DeviceOp, DevicePage};
use crate::form_set::Forms;
use crate::specs;
use config::Device;
use paxcore::{PortId, RequestId};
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

/// A change of the devices by this window: the devices with their ports before and after it. The
/// core carries it out at once, before it takes the settings with it or refuses them.
#[derive(Debug)]
pub(super) struct DevicesChanged {
    pub(super) before: Vec<(PortId, Device)>,
    pub(super) after: Vec<(PortId, Device)>,
    /// The question sent behind the settings: the core answers it after a refusal, so with the
    /// answer they are taken, and a refusal that comes later is that of another change.
    pub(super) asked: Option<RequestId>,
}

impl App {
    /// The devices of the settings with their ports.
    pub(super) fn devices_on_ports(&self) -> Vec<(PortId, Device)> {
        self.model.ports.devices.iter().copied().zip(self.config.devices.iter().cloned()).collect()
    }

    /// The core has refused the settings with this window's change of the devices; `devices` apply
    /// again, their ports `told` with them: what the core is to do so that they run again as they
    /// were. None: there is nothing to take back, or the port of one is not known.
    fn devices_refused(
        &mut self,
        devices: &[Device],
        told: Option<&[Option<PortId>]>,
    ) -> Option<(DevicePage, Vec<DeviceOp>)> {
        let DevicesChanged { before, after, .. } = self.devices_changed.take()?;
        let known: Vec<(PortId, Device)> =
            self.devices_on_ports().into_iter().chain(before.iter().cloned()).collect();
        let is_on = |list: &[(PortId, Device)], port| list.iter().any(|(p, _)| *p == port);
        let mut now: Vec<(PortId, Device)> = Vec::new();
        for (i, d) in devices.iter().enumerate() {
            let same = known.iter().find(|(p, k)| k.kind == d.kind && !is_on(&now, *p));
            // (one of another window)
            let told = || told?.get(i).copied()?.filter(|p| !is_on(&now, *p) && !is_on(&after, *p));
            let port = same.map(|(p, _)| *p).or_else(told)?;
            now.push((port, d.clone()));
        }
        // what runs: the devices as this window has made them and those of the other one
        let others = now.iter().filter(|(p, _)| !is_on(&after, *p) && !is_on(&before, *p));
        let (ports, running): (Vec<PortId>, Vec<Device>) =
            after.iter().chain(others).cloned().unzip();
        let mut ctx = self.model.ports.device_context(self.core.as_ref());
        (ctx.ports, ctx.views) = (ports, Default::default());
        let mut page = DevicePage::new(&running, ctx);
        let ops = page.take_back(now);
        Some((page, ops))
    }

    /// The settings with this window's change of the devices are sent: the question behind them.
    pub(super) fn ask_devices_taken(&mut self) {
        if self.devices_changed.as_ref().is_none_or(|d| d.asked.is_some()) {
            return;
        }
        let request = self.new_request();
        self.core.send(paxcore::Command::CoreSettings { request });
        if let Some(d) = &mut self.devices_changed {
            d.asked = Some(request);
        }
    }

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
        let back = if refused {
            self.devices_refused(&config.devices, device_numbers.as_deref())
        } else {
            None
        };
        let device_numbers = back.as_ref().map(|(page, _)| page.ports()).or(device_numbers);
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
        if let Some((page, ops)) = back {
            let devices = self.config.devices.clone();
            self.devices_applied(&page, ops, devices);
            self.devices_changed = None;
        }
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
