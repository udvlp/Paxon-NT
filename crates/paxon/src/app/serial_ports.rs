//! The serial ports in the open dialog of a device: USB adapters come and go, so the core is
//! asked for them again and again while a dialog lists them.

use portable::time::{Duration, Instant};

use paxcore::Command;
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use portable::Every as Ticker;

/// How often the core is asked.
const INTERVAL: Duration = Duration::from_secs(1);
/// After this an answer that has not come is given up (the core was lost).
const GIVE_UP: Duration = Duration::from_secs(10);

/// What is asked for at present.
#[derive(Default)]
pub(super) struct Asking {
    /// Wakes the event loop; None while no dialog lists serial ports.
    ticker: Option<Ticker>,
    /// When the core was asked last.
    asked: Option<Instant>,
    /// Its answer is still to come: a busy core is not asked again meanwhile.
    waiting: bool,
}

impl App {
    /// At each wake of the event loop, and when a dialog of a device opens: asks the core for
    /// its serial ports when they are due. A core of before told them once, when the settings
    /// were opened.
    pub(super) fn serial_ports_wake(&mut self) {
        let shown = self
            .dialogs
            .find_mut::<SettingsWindow>()
            .is_some_and(|(_, s)| s.d.ports_dialog().is_some());
        if !shown || !self.core.lists_serial_ports() {
            self.ui.serial_ports = Asking::default();
            return;
        }
        let asking = &mut self.ui.serial_ports;
        if asking.ticker.is_none() {
            let wake = self.wake.clone();
            asking.ticker = Ticker::start("serial-ports", INTERVAL, move || wake());
        }
        let now = Instant::now();
        // (the thread's ticks come a little early or late)
        let wait = if asking.waiting { GIVE_UP } else { INTERVAL - INTERVAL / 4 };
        if asking.asked.is_some_and(|t| now < t + wait) {
            return;
        }
        asking.asked = Some(now);
        asking.waiting = true;
        let request = self.new_request();
        self.core.send(Command::SerialPorts { request });
    }

    /// The core's answer.
    pub(super) fn serial_ports_told(&mut self, cx: &mut Context, ports: Vec<String>) {
        self.ui.serial_ports.waiting = false;
        if self.model.ports.hardware.serial_ports == ports {
            return;
        }
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>() {
            s.d.set_serial_ports(ports.clone());
        }
        self.model.ports.hardware.serial_ports = ports;
        self.update_port_lists(cx);
    }

    /// The open dialog of a device lists the serial ports as they were told last.
    pub(super) fn update_port_lists(&mut self, cx: &mut Context) {
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>()
            && let Some(id) = s.d.ports_dialog().and_then(|form| cx.find(form))
            && let Some(root) = cx.get(id)
        {
            s.d.update_ports(root);
        }
    }
}
