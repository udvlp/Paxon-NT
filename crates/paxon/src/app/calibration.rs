//! The calibration of a TNC, started and stopped on the settings' device page. The core does not
//! tell when it is over: it lasts the time asked for, and so long the page offers to stop it.

use std::time::{Duration, Instant};

use paxcore::{Command, PortId};
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use super::ticker::Ticker;

/// A calibration lasts so long (the transmitter must not stay on for good).
const MINUTES: u32 = 1;
/// How often is looked whether one is over.
const TICK: Duration = Duration::from_secs(1);

impl App {
    /// The TNC of `port` starts to calibrate, or stops.
    pub(super) fn calibrate(&mut self, port: PortId, start: bool) {
        let minutes = if start { MINUTES } else { 0 };
        self.core.send(Command::Calibrate { port, minutes });
        if !start {
            self.model.ports.calibrations.remove(&port);
            return;
        }
        let until = Instant::now() + Duration::from_secs(60 * u64::from(MINUTES));
        self.model.ports.calibrations.insert(port, until);
        if self.ui.calibration.is_none() {
            let wake = self.wake.clone();
            self.ui.calibration = Ticker::start("calibration", TICK, move || wake());
        }
    }

    /// At each wake of the event loop: the calibrations over at `now` are forgotten, and the
    /// device page offers to start one again.
    pub(super) fn calibration_wake(&mut self, cx: &mut Context, now: Instant) {
        let running = &mut self.model.ports.calibrations;
        let before = running.len();
        running.retain(|_, until| *until > now);
        if running.is_empty() {
            self.ui.calibration = None;
        }
        if running.len() != before
            && let Some((id, s)) = self.dialogs.find_mut::<SettingsWindow>()
            && let Some(root) = cx.get(id)
        {
            s.d.set_calibrations(root, &self.model.ports.calibrations);
        }
    }
}
