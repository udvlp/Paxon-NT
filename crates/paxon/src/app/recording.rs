//! File › Record monitor: the frames of all radio channels go into a file for Wireshark
//! ([`crate::pcapng`]) on this computer. The core is asked for them as long as it lasts.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use paxcore::{Command, PortId, RadioId, RecordedFrame, RequestId};
use widgets::window::Context;

use super::heard::channel_of;
use super::ticker::Ticker;
use super::{App, ui};
use crate::forms::main::id as main_win;
use crate::pcapng;

/// How often the core is asked.
const INTERVAL: Duration = Duration::from_secs(1);
/// A question without an answer (the connection to the core was lost) is asked again.
const ANSWER: Duration = Duration::from_secs(5);

/// A recording that runs.
pub(super) struct Recording {
    path: PathBuf,
    file: File,
    interfaces: pcapng::Interfaces<(PortId, u8)>,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    /// The last question.
    asked: Option<Instant>,
    /// It waits for its answer.
    request: Option<RequestId>,
    /// The number of the last frame; None before the first answer.
    last: Option<u32>,
}

impl App {
    /// Starts a recording into a file the user names, or ends the one that runs.
    pub(super) fn toggle_recording(&mut self, cx: &mut Context) {
        use i18n::channel as t;
        if self.ui.recording.is_some() {
            self.end_recording(cx);
            return;
        }
        if !self.core.records_frames() {
            self.ui.add_report(t::RECORD_OLD_CORE.text().to_string());
            (self.wake)();
            return;
        }
        let at = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H-%M");
        let name = format!("{} {at}.pcapng", t::MONITOR_CAPTION.text());
        let dir = self.folders().reception;
        let Some(mut path) =
            self.ui.host.pick_save(t::RECORD_TITLE.text(), &dir, &name, t::RECORD_FILTER.text())
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("pcapng");
        }
        let program = format!("Paxon NT {}", crate::version::RELEASE);
        let file = File::create(&path)
            .and_then(|mut f| f.write_all(&pcapng::section(&program)).map(|()| f));
        match file {
            Ok(file) => {
                let wake = self.wake.clone();
                self.ui.recording = Some(Recording {
                    path,
                    file,
                    interfaces: pcapng::Interfaces::default(),
                    _ticker: Ticker::start("recording", INTERVAL, move || wake()),
                    asked: None,
                    request: None,
                    last: None,
                });
                self.show_recording(cx);
                self.recording_wake();
            }
            Err(e) => self.recording_failed(&path, &e),
        }
    }

    /// The recording ends; what came before is in its file.
    pub(super) fn end_recording(&mut self, cx: &mut Context) {
        if self.ui.recording.take().is_some() {
            self.show_recording(cx);
        }
    }

    fn recording_failed(&mut self, path: &std::path::Path, e: &std::io::Error) {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        self.ui.add_report(i18n::tr!(i18n::channel::RECORD_FAILED, file, e.to_string()));
        (self.wake)();
    }

    /// The menu item is checked while it runs.
    fn show_recording(&self, cx: &mut Context) {
        let on = self.ui.recording.is_some();
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(root, main_win::RECORD_MONITOR, on);
        }
    }

    /// At each wake of the event loop: asks the core for the frames since the last answer.
    pub(super) fn recording_wake(&mut self) {
        let Some(r) = &self.ui.recording else { return };
        let now = Instant::now();
        // (the thread's ticks come a little early or late)
        let wait = if r.request.is_some() { ANSWER } else { INTERVAL - INTERVAL / 4 };
        if r.asked.is_some_and(|t| now < t + wait) {
            return;
        }
        let after = r.last;
        let request = self.new_request();
        if let Some(r) = &mut self.ui.recording {
            (r.asked, r.request) = (Some(now), Some(request));
        }
        self.core.send(Command::Frames { request, after });
    }

    /// The core's answer.
    pub(super) fn frames_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        last: u32,
        frames: Vec<RecordedFrame>,
    ) {
        let channels = self.radio_channels();
        let Some(r) = self.ui.recording.as_mut().filter(|r| r.request == Some(request)) else {
            return;
        };
        r.request = None;
        r.last = Some(last);
        let mut out = Vec::new();
        for f in frames {
            let name = || match channel_of(&channels, f.port, RadioId::Port(f.radio)) {
                Some(i) => channels[i].name.clone(),
                None => format!("Port {}", f.port.0),
            };
            out.extend(r.interfaces.frame((f.port, f.radio), name, f.sent, f.at, &f.data));
        }
        if let Err(e) = r.file.write_all(&out) {
            let path = r.path.clone();
            self.end_recording(cx);
            self.recording_failed(&path, &e);
        }
    }
}
