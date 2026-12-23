//! How the soundmodems receive (level, frames, damaged frames): the core is asked for it only
//! while a window shows it, the dialog of a soundmodem in the settings or the device status.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use paxcore::{Command, DeviceStatus, PortId, SignalStats};
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use super::ticker::Ticker;
use crate::forms::soundmodem_device::id as soundmodem;

/// How often the core is asked for the dialog, whose gauge follows the signal, and for the
/// device status.
const DIALOG: Duration = Duration::from_millis(250);
const STATUS: Duration = Duration::from_secs(1);

/// What is asked for at present.
#[derive(Default)]
pub(super) struct Asking {
    /// Wakes the event loop; None while no window shows a soundmodem.
    ticker: Option<Ticker>,
    /// When each port was asked for last.
    asked: BTreeMap<PortId, Instant>,
}

impl App {
    /// The soundmodems a window shows and how often each is asked for.
    fn signals_shown(&mut self) -> BTreeMap<PortId, Duration> {
        let mut ports = BTreeMap::new();
        if self.ui.device_status.is_some() {
            let devices = self.config.devices.iter().zip(&self.model.ports.devices);
            for (d, &port) in devices {
                let ready = self
                    .model
                    .ports
                    .states
                    .get(&port)
                    .is_some_and(|s| s.status == DeviceStatus::Ready);
                if ready && matches!(d.kind, config::DeviceKind::Soundmodem(_)) {
                    ports.insert(port, STATUS);
                }
            }
        }
        if let Some((_, s)) = self.dialogs.find_mut::<SettingsWindow>()
            && let Some(port) = s.d.soundmodem_open()
        {
            ports.insert(port, DIALOG);
        }
        ports
    }

    /// At each wake of the event loop, and when a window that shows a soundmodem opens: asks
    /// the core for the figures that are due.
    pub(super) fn signal_wake(&mut self, _cx: &mut Context) {
        let ports = self.signals_shown();
        if ports.is_empty() {
            self.ui.signal = Asking::default();
            self.model.ports.signals.clear();
            return;
        }
        if self.ui.signal.ticker.is_none() {
            let wake = self.wake.clone();
            self.ui.signal.ticker = Ticker::start("signal", DIALOG, move || wake());
        }
        let now = Instant::now();
        // (the thread's ticks come a little early or late)
        let early = DIALOG / 4;
        for (port, interval) in ports {
            let asked = self.ui.signal.asked.get(&port);
            if asked.is_none_or(|&t| now + early >= t + interval) {
                self.ui.signal.asked.insert(port, now);
                let request = self.new_request();
                self.core.send(Command::SignalStats { request, port });
            }
        }
    }

    /// The core's answer: the windows show it.
    pub(super) fn signal_told(
        &mut self,
        cx: &mut Context,
        port: PortId,
        stats: Option<SignalStats>,
    ) {
        let open =
            self.dialogs.find_mut::<SettingsWindow>().and_then(|(_, s)| s.d.soundmodem_open());
        if open == Some(port)
            && let Some(root) = cx.find(soundmodem::FORM).and_then(|id| cx.get(id))
        {
            crate::device_page::show_signal(root, stats.as_ref());
        }
        match stats {
            Some(s) => self.model.ports.signals.insert(port, s),
            None => self.model.ports.signals.remove(&port),
        };
        self.device_status_signals(cx);
    }
}
