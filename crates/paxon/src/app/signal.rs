//! How the soundmodems receive (level, frames, damaged frames): the core is asked for it only
//! while a window shows it, the dialog of a soundmodem in the settings or the device status.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paxcore::{Command, DeviceStatus, PortId, SignalStats};
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use crate::forms::soundmodem_device::id as soundmodem;

/// How often the core is asked for the dialog, whose gauge follows the signal, and for the
/// device status.
const DIALOG: Duration = Duration::from_millis(250);
const STATUS: Duration = Duration::from_secs(1);

/// What is asked for at present.
#[derive(Default)]
pub(super) struct Asking {
    /// Ends the thread that wakes the event loop; None while no window shows a soundmodem.
    stop: Option<Arc<AtomicBool>>,
    /// When each port was asked for last.
    asked: BTreeMap<PortId, Instant>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.end();
    }
}

impl Asking {
    fn end(&mut self) {
        if let Some(s) = self.stop.take() {
            s.store(true, Ordering::Relaxed);
        }
        self.asked.clear();
    }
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
            self.ui.signal.end();
            self.model.ports.signals.clear();
            return;
        }
        if self.ui.signal.stop.is_none() {
            let stop = Arc::new(AtomicBool::new(false));
            let (wake, flag) = (self.wake.clone(), stop.clone());
            let ticks = move || {
                while !flag.load(Ordering::Relaxed) {
                    std::thread::sleep(DIALOG);
                    wake();
                }
            };
            if std::thread::Builder::new().name("signal".into()).spawn(ticks).is_ok() {
                self.ui.signal.stop = Some(stop);
            }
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
