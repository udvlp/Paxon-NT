//! The serial ports, sound cards and USB modems in the open dialog of a device: they come and go
//! with the USB, so the core is asked for them again and again while a dialog lists them.

use portable::time::{Duration, Instant};

use paxcore::Command;
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use portable::Every as Ticker;

/// How often the core is asked for its serial ports.
const INTERVAL: Duration = Duration::from_secs(1);
/// How often for all its devices: looking for the sound cards takes longer.
const INTERVAL_ALL: Duration = Duration::from_secs(3);
/// After this an answer that has not come is given up (the core was lost).
const GIVE_UP: Duration = Duration::from_secs(10);

/// What is asked for at present.
#[derive(Default)]
pub(super) struct Asking {
    /// Wakes the event loop; None while no dialog lists devices.
    ticker: Option<Ticker>,
    ports: Question,
    all: Question,
}

/// Something the core is asked for again and again.
#[derive(Default)]
struct Question {
    /// When the core was asked last.
    asked: Option<Instant>,
    /// Its answer is still to come: a busy core is not asked again meanwhile.
    waiting: bool,
}

impl Question {
    /// Whether it is time to ask, which counts as asked.
    fn is_due(&mut self, now: Instant, interval: Duration) -> bool {
        // (the thread's ticks come a little early or late)
        let wait = if self.waiting { GIVE_UP } else { interval - INTERVAL / 4 };
        if self.asked.is_some_and(|t| now < t + wait) {
            return false;
        }
        *self = Question { asked: Some(now), waiting: true };
        true
    }
}

impl App {
    /// At each wake of the event loop, and when a dialog of a device opens: asks the core for
    /// the devices the dialog lists when they are due. A core of before tells its serial ports
    /// with all its devices only, which it is not asked for without sound cards in the dialog.
    pub(super) fn serial_ports_wake(&mut self) {
        let lists = self.dialogs.find_mut::<SettingsWindow>().map(|(_, s)| s.d.dialog_lists());
        let (ports, cards) = lists.unwrap_or_default();
        let ports = ports && self.core.lists_serial_ports();
        if !ports && !cards {
            self.ui.serial_ports = Asking::default();
            return;
        }
        let asking = &mut self.ui.serial_ports;
        if asking.ticker.is_none() {
            let wake = self.wake.clone();
            asking.ticker = Ticker::start("serial-ports", INTERVAL, move || wake());
        }
        let now = Instant::now();
        let ports = ports && asking.ports.is_due(now, INTERVAL);
        let all = cards && asking.all.is_due(now, INTERVAL_ALL);
        if ports {
            let request = self.new_request();
            self.core.send(Command::SerialPorts { request });
        }
        if all {
            let request = self.new_request();
            self.core.send(Command::ListHardware { request });
        }
    }

    /// The core has told which devices its computer has.
    pub(super) fn hardware_told(&mut self, cx: &mut Context, hardware: paxcore::Hardware) {
        self.ui.serial_ports.all.waiting = false;
        if self.model.ports.hardware == hardware {
            return;
        }
        if let Some((form, s)) = self.dialogs.find_mut::<SettingsWindow>() {
            s.d.set_hardware(cx.get(form), hardware.clone());
        }
        self.model.ports.hardware = hardware;
        self.update_port_lists(cx);
    }

    /// The core has told its serial ports.
    pub(super) fn serial_ports_told(&mut self, cx: &mut Context, ports: Vec<String>) {
        self.ui.serial_ports.ports.waiting = false;
        if self.model.ports.hardware.serial_ports == ports {
            return;
        }
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>() {
            s.d.set_serial_ports(ports.clone());
        }
        self.model.ports.hardware.serial_ports = ports;
        self.update_port_lists(cx);
    }

    /// The open dialog of a device lists the devices as they were told last.
    pub(super) fn update_port_lists(&mut self, cx: &mut Context) {
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>()
            && let Some(id) = s.d.ports_dialog().and_then(|form| cx.find(form))
            && let Some(root) = cx.get(id)
        {
            s.d.update_ports(root);
        }
    }
}
