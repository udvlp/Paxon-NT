//! The calibration of a TNC and the test signals of a soundmodem, started and stopped on the
//! settings' device page. The core does not tell when one is over: it lasts the time asked for,
//! and so long the page offers to stop it.

use portable::time::{Duration, Instant};

use paxcore::{Command, PortId, TestSignal};
use widgets::window::Context;

use super::App;
use super::settings_dlg::SettingsWindow;
use portable::Every as Ticker;

/// A calibration or test signal lasts so long (the transmitter must not stay on for good).
const MINUTES: u32 = 1;
/// How often is looked whether one is over.
const TICK: Duration = Duration::from_secs(1);

impl App {
    /// The TNC of `port` starts to calibrate, or stops.
    pub(super) fn calibrate(&mut self, port: PortId, start: bool) {
        let minutes = if start { MINUTES } else { 0 };
        self.core.send(Command::Calibrate { port, minutes });
        self.calibrates(port, start);
    }

    /// The soundmodem of `port` sends `signal`; None: no more.
    pub(super) fn test_signal(&mut self, port: PortId, signal: Option<TestSignal>) {
        let seconds = if signal.is_some() { 60 * MINUTES } else { 0 };
        let start = signal.is_some();
        let signal = signal.unwrap_or(TestSignal::Alternating);
        self.core.send(Command::TestSignal { port, signal, seconds });
        self.calibrates(port, start);
    }

    /// Keeps until when `port` calibrates.
    fn calibrates(&mut self, port: PortId, start: bool) {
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
