//! Two windows beside the main window that are not in Paxon 3: the search in the console of
//! the active channel (Edit › Find, Ctrl+F; Find next, Ctrl+G) and the link inspector
//! (View › Link inspector), a window for each channel, which shows how its link works.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paxcore::{Command, LinkStats};
use widgets::Control;
use widgets::console::{Search, View};
use widgets::input::Event;
use widgets::widget::{DialogResult, Kind};
use widgets::window::{Context, Flow, FormId};

use i18n::tr;

use super::App;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;
use crate::forms::find::id as find;
use crate::forms::link_inspector::{self as li_form, id as li};
use crate::forms::main::id as main_win;

/// The search: what was looked for last (also once the dialog is closed, for Find next) and
/// the dialog while it is open.
#[derive(Default)]
pub(super) struct Find {
    pub(super) form: Option<FormId>,
    pub(super) search: Search,
    /// Upwards (towards older text), as the dialog says.
    pub(super) up: bool,
}

/// The link inspector of a channel while it is open.
pub(super) struct Inspector {
    form: FormId,
    pub(super) channel: usize,
    /// Where it opened beside another one (logical pixels): not a place to keep.
    beside: Option<(i32, i32)>,
    /// When the figures were asked for last.
    asked: Option<Instant>,
    /// The previous answer and when it came: the rates are the difference to it.
    last: Option<(Instant, LinkStats)>,
    samples: VecDeque<Sample>,
    /// Ends the thread that wakes the event loop once a second.
    stop: Arc<AtomicBool>,
}

/// One second of a link.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    /// Bytes a second received and handed to the link.
    rx: f64,
    tx: f64,
    unack: f64,
    max_frame: f64,
    /// Seconds.
    t1: f64,
    srtt: f64,
    /// I frames sent again in this second.
    resent: f64,
    tries: f64,
}

/// The find dialog; what it searches is in `Find`, which outlives it.
struct FindDialog;

impl Dialog for FindDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        app.find_event(forms, cx, event)
    }

    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        _: &mut Control,
    ) {
        app.find_closed(cx);
    }
}

/// The window of the link inspector of a channel; its figures are in `Inspector`, which the
/// core's answers reach.
struct InspectorDialog {
    channel: usize,
}

impl Dialog for InspectorDialog {
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.inspector_closed(cx, self.channel, root);
    }
}

/// How often the inspector asks for the figures.
const INTERVAL: Duration = Duration::from_secs(1);

/// How far right of and below the last one another inspector opens (logical pixels).
const CASCADE: i32 = 24;

impl Sample {
    /// The sample of `now` after `last` (None: the first one, no rates yet).
    fn of(now: &LinkStats, last: Option<(f64, &LinkStats)>) -> Sample {
        let status = now.status.unwrap_or_default();
        let (rx, tx, resent) = match last {
            Some((secs, l)) if secs > 0.0 => (
                now.rx_bytes.saturating_sub(l.rx_bytes) as f64 / secs,
                now.tx_bytes.saturating_sub(l.tx_bytes) as f64 / secs,
                match (now.l2, l.l2) {
                    (Some(a), Some(b)) => a.i_resent.saturating_sub(b.i_resent) as f64,
                    _ => 0.0,
                },
            ),
            _ => (0.0, 0.0, 0.0),
        };
        let (t1, srtt) = match now.l2 {
            Some(l2) => (l2.t1 as f64 / 1000.0, l2.srtt as f64 / 1000.0),
            // a link port reports FRACK in seconds (0: DAMA), no round trip
            None => (status.frack.unwrap_or(0) as f64, 0.0),
        };
        Sample {
            rx,
            tx,
            unack: status.unack as f64,
            max_frame: status.max_frame.unwrap_or(0) as f64,
            t1,
            srtt,
            resent,
            tries: status.tries as f64,
        }
    }
}

impl App {
    // ---------------------------------------------------------------------------------------
    // Find

    /// Edit › Find: opens the dialog (or brings it to the front) with the text selected in
    /// one line of the console, else what was looked for last.
    pub(super) fn open_find(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(id) = self.ui.find.form {
            cx.bring_to_front(id);
            cx.set_focus(id, find::TEXT);
            return;
        }
        let console = self.console_of(self.model.active);
        let selected = cx
            .root()
            .find(&console)
            .and_then(|c| c.console())
            .map(|b| b.selected_text())
            .filter(|t| !t.is_empty() && !t.contains(['\r', '\n']));
        if let Some(text) = selected {
            self.ui.find.search.text = text;
        }
        let Ok(mut form) = forms.load(find::FORM, cx.fonts()) else { return };
        let f = &self.ui.find;
        ui::set_text(&mut form, find::TEXT, &f.search.text);
        ui::set_checked(&mut form, find::MATCH_CASE, f.search.match_case);
        ui::set_checked(&mut form, find::UP, f.up);
        ui::set_checked(&mut form, find::DOWN, !f.up);
        let id = self.dialogs.show(cx, form, FindDialog);
        self.ui.find.form = Some(id);
        self.find_highlight(cx);
    }

    /// Edit › Find next (Ctrl+G) and the dialog's button: the next match in the console of the
    /// active channel; without a text the dialog opens.
    pub(super) fn find_next(&mut self, forms: &Forms, cx: &mut Context) {
        if self.ui.find.search.text.is_empty() {
            self.open_find(forms, cx);
            return;
        }
        let up = self.ui.find.up;
        // without the dialog the matches get no background (it would stay)
        let dialog = self.ui.find.form.is_some();
        let found = self.with_find_console(cx, |buf, view| {
            let found = buf.find_next(view, up);
            if !dialog {
                buf.set_search(None);
            }
            found
        });
        if found == Some(false) {
            self.ui.host.beep();
        }
        self.find_count(cx);
    }

    /// The matches of the text in the dialog get a background in the console of the active
    /// channel (and lose it in another one searched before); the dialog shows how many.
    fn find_highlight(&mut self, cx: &mut Context) {
        let search = self.ui.find.search.clone();
        self.with_find_console(cx, |buf, _| buf.set_search(Some(search)));
        self.find_count(cx);
    }

    /// The dialog's count of the matches.
    fn find_count(&mut self, cx: &mut Context) {
        let Some(id) = self.ui.find.form else { return };
        let count = self.with_find_console(cx, |buf, _| buf.match_count()).unwrap_or(0);
        let text = match count {
            _ if self.ui.find.search.text.is_empty() => String::new(),
            0 => tr!(i18n::form::find::NOT_FOUND).to_string(),
            n => tr!(i18n::form::find::COUNT, n),
        };
        if let Some(d) = cx.get(id) {
            ui::set_caption(d, find::COUNT, &text);
        }
    }

    /// Runs `f` with the console of the active channel and its view, the search set; the
    /// console searched before loses its matches. None without the main window.
    fn with_find_console<R>(
        &mut self,
        cx: &mut Context,
        f: impl FnOnce(&mut widgets::console::Buffer, &View) -> R,
    ) -> Option<R> {
        let console = self.console_of(self.model.active);
        let main = cx.find(main_win::FORM)?;
        let fonts = cx.fonts();
        let root = cx.get(main)?;
        self.clear_matches(root, Some(&console));
        let c = root.find_mut(&console)?;
        let view = c.console_view(fonts);
        let buf = c.console_mut()?;
        buf.set_search(Some(self.ui.find.search.clone()));
        Some(f(buf, &view))
    }

    /// Events of the find dialog.
    fn find_event(&mut self, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == find::TEXT => {
                self.ui.find.search.text = ui::text(cx.root(), find::TEXT);
                self.find_highlight(cx);
            }
            Event::Click(n) if n == find::MATCH_CASE => {
                self.ui.find.search.match_case = ui::checked(cx.root(), find::MATCH_CASE);
                self.find_highlight(cx);
            }
            Event::Click(n) if n == find::UP || n == find::DOWN => {
                self.ui.find.up = ui::checked(cx.root(), find::UP);
            }
            Event::Click(n) if n == find::FIND_NEXT => self.find_next(forms, cx),
            _ => {}
        }
        Flow::Continue
    }

    /// The find dialog has closed: the matches lose their background.
    fn find_closed(&mut self, cx: &mut Context) {
        self.ui.find.form = None;
        if let Some(root) = cx.find(main_win::FORM).and_then(|main| cx.get(main)) {
            self.clear_matches(root, None);
        }
    }

    /// The consoles of the main window `root` but `keep` lose the background of their matches
    /// (the monitor's buffer moves between two controls).
    fn clear_matches(&self, root: &mut Control, keep: Option<&str>) {
        let names = (0..=self.model.channel_count()).map(super::console_name);
        for name in names.chain([super::MONITOR_VIEW.to_string()]) {
            if keep != Some(name.as_str())
                && let Some(buf) = root.find_mut(&name).and_then(|c| c.console_mut())
            {
                buf.set_search(None);
            }
        }
    }

    /// The active channel changed: the matches move to its console.
    pub(super) fn find_channel_changed(&mut self, cx: &mut Context) {
        if self.ui.find.form.is_some() {
            self.find_highlight(cx);
        }
    }

    // ---------------------------------------------------------------------------------------
    // Link inspector

    /// The open link inspector of channel `no`.
    pub(super) fn inspector_of(&self, no: usize) -> Option<&Inspector> {
        self.ui.inspectors.iter().find(|i| i.channel == no)
    }

    /// View › Link inspector: opens or closes that of the active channel (the monitor has
    /// none). It stays with its channel, whichever becomes the active one.
    pub(super) fn toggle_link_inspector(&mut self, forms: &Forms, cx: &mut Context) {
        let channel = self.model.active;
        if channel == 0 {
            return;
        }
        if let Some(i) = self.inspector_of(channel) {
            cx.close(i.form, DialogResult::Cancel);
            return;
        }
        let Ok(mut form) = forms.load(li::FORM, cx.fonts()) else { return };
        // beside the one opened last, else where one was the last time
        let last = self.ui.inspectors.last().map(|i| i.form).and_then(|last| {
            cx.store_placement(last);
            let placement = cx.get(last)?.window()?.placement;
            let (x, y) = placement.saved()?;
            Some((x + CASCADE, y + CASCADE, placement.saved_scale().map(widgets::Scale::dpi)))
        });
        let p = self.config.run.windows.link_inspector;
        let place = last.or_else(|| Some((p.x?, p.y?, p.dpi)));
        if let (Some(win), Some((x, y, dpi))) = (form.window_mut(), place) {
            win.placement = super::main_window::saved_placement(x, y, dpi);
        }
        let id = self.dialogs.show(cx, form, InspectorDialog { channel });
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, flag) = (self.wake.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("link inspector".into()).spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(INTERVAL);
                wake();
            }
        });
        self.ui.inspectors.push(Inspector {
            form: id,
            channel,
            beside: last.map(|(x, y, _)| (x, y)),
            asked: None,
            last: None,
            samples: VecDeque::new(),
            stop,
        });
        self.inspectors_wake();
        self.inspectors_show(cx);
    }

    /// At each wake of the event loop: asks the core once a second for the figures of the
    /// links with an inspector.
    pub(super) fn inspectors_wake(&mut self) {
        let now = Instant::now();
        let mut due = Vec::new();
        for i in &mut self.ui.inspectors {
            if i.asked.is_none_or(|t| now >= t + INTERVAL - Duration::from_millis(100)) {
                i.asked = Some(now);
                due.extend(paxcore::ChannelNo::new(i.channel));
            }
        }
        for channel in due {
            // (an answer counts for the inspector of its channel, whoever asked)
            let request = self.new_request();
            self.core.send(Command::LinkStats { request, channel });
        }
    }

    /// The channels above `n` are gone: their inspectors close.
    pub(super) fn close_inspectors_above(&self, cx: &mut Context, n: usize) {
        for i in self.ui.inspectors.iter().filter(|i| i.channel > n) {
            cx.close(i.form, DialogResult::Cancel);
        }
    }

    /// The core's answer: a sample more for the charts.
    pub(super) fn inspector_stats(
        &mut self,
        cx: &mut Context,
        channel: usize,
        stats: Option<LinkStats>,
    ) {
        let Some(i) = self.ui.inspectors.iter_mut().find(|i| i.channel == channel) else { return };
        let now = Instant::now();
        match stats {
            Some(s) => {
                let last = i.last.as_ref().map(|(t, l)| (now.duration_since(*t).as_secs_f64(), l));
                i.samples.push_back(Sample::of(&s, last));
                while i.samples.len() > li_form::SPAN {
                    i.samples.pop_front();
                }
                i.last = Some((now, s));
            }
            None => {
                i.last = None;
                i.samples.clear();
            }
        }
        if let Some(i) = self.inspector_of(channel) {
            self.inspector_show(cx, i);
        }
    }

    /// All windows, as they were told last (after a change of the language).
    pub(super) fn inspectors_show(&self, cx: &mut Context) {
        for i in &self.ui.inspectors {
            self.inspector_show(cx, i);
        }
    }

    /// The window: its channel, the path and state of the link, the charts and the counters.
    fn inspector_show(&self, cx: &mut Context, i: &Inspector) {
        let no = i.channel;
        let stats = i.last.as_ref().map(|&(_, s)| s);
        let channel = tr!(i18n::form::link_inspector::CHANNEL, no);
        let title = format!("{} - {channel}", tr!(i18n::form::link_inspector::TITLE));
        let info = self.model.info(no).filter(|_| stats.is_some());
        let path = match info {
            Some(info) => {
                let to = format!("{} {}", info.call, info.digis);
                tr!(i18n::form::link_inspector::PATH, &info.my_call, to.trim())
            }
            None => tr!(i18n::form::link_inspector::NO_LINK).to_string(),
        };
        let state = match (info, stats) {
            (Some(_), Some(s)) => {
                let mut words = Vec::new();
                let st = s.status.unwrap_or_default();
                if !st.state_text().is_empty() {
                    words.push(st.state_text());
                }
                if s.l2.is_some_and(|l| l.dama) || st.frack == Some(0) {
                    words.push("DAMA".into());
                }
                words.join(" · ")
            }
            _ => String::new(),
        };
        let (frames, bytes) = match stats.filter(|_| info.is_some()) {
            Some(s) => (
                match s.l2 {
                    Some(l) => tr!(
                        i18n::form::link_inspector::FRAMES_COUNTS,
                        l.i_sent,
                        l.i_resent,
                        l.i_received,
                        l.rejects
                    ),
                    None => tr!(i18n::form::link_inspector::FRAMES_UNKNOWN).to_string(),
                },
                tr!(i18n::form::link_inspector::BYTES, s.rx_bytes, s.tx_bytes),
            ),
            None => (String::new(), String::new()),
        };
        let column = |f: fn(&Sample) -> f64| i.samples.iter().map(f).collect::<Vec<f64>>();
        let charts: [(&str, [Vec<f64>; 2]); 4] = [
            (li::THROUGHPUT, [column(|s| s.rx), column(|s| s.tx)]),
            (li::FRAMES, [column(|s| s.max_frame), column(|s| s.unack)]),
            (li::TIMES, [column(|s| s.t1), column(|s| s.srtt)]),
            (li::REPEATS, [column(|s| s.resent), column(|s| s.tries)]),
        ];
        let Some(root) = cx.get(i.form) else { return };
        root.set_caption(&title);
        ui::set_caption(root, li::PATH, &path);
        ui::set_caption(root, li::STATE, &state);
        ui::set_caption(root, li::FRAME_COUNTS, &frames);
        ui::set_caption(root, li::BYTE_COUNTS, &bytes);
        for (name, values) in charts {
            if let Some(Kind::Chart(c)) = root.find_mut(name).map(|c| &mut c.kind) {
                for (s, v) in c.series.iter_mut().zip(values) {
                    s.values = v;
                }
            }
        }
    }

    /// The link inspector of `channel` has closed: its thread ends, its place is kept, unless
    /// it is only the one beside another inspector.
    fn inspector_closed(&mut self, cx: &mut Context, channel: usize, root: &Control) {
        let Some(at) = self.ui.inspectors.iter().position(|i| i.channel == channel) else { return };
        let i = self.ui.inspectors.remove(at);
        i.stop.store(true, Ordering::Relaxed);
        let placement = root.window().map(|w| w.placement);
        let saved = placement.and_then(|p| p.saved());
        let unmoved =
            |(x, y): (i32, i32), (a, b): (i32, i32)| (x - a).abs() < 2 && (y - b).abs() < 2;
        if !i.beside.zip(saved).is_some_and(|(b, s)| unmoved(b, s)) {
            self.config.run.windows.link_inspector = config::Position {
                x: saved.map(|(x, _)| x),
                y: saved.map(|(_, y)| y),
                dpi: placement.and_then(|p| p.saved_scale()).map(widgets::Scale::dpi),
                ..config::Position::default()
            };
        }
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            self.ui_status(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxcore::{L2Stats, LinkStatus};

    #[test]
    fn a_sample_has_the_rates_since_the_last() {
        let l2 = L2Stats { srtt: 1500, t1: 4000, i_sent: 10, i_resent: 1, ..Default::default() };
        let first = LinkStats {
            status: Some(LinkStatus {
                unack: 2,
                tries: 1,
                max_frame: Some(7),
                ..Default::default()
            }),
            rx_bytes: 1000,
            tx_bytes: 500,
            l2: Some(l2),
        };
        let s = Sample::of(&first, None);
        assert_eq!((s.rx, s.tx, s.resent), (0.0, 0.0, 0.0), "no rates without a sample before");
        assert_eq!((s.unack, s.max_frame, s.t1, s.srtt, s.tries), (2.0, 7.0, 4.0, 1.5, 1.0));
        let next = LinkStats {
            rx_bytes: 3000,
            tx_bytes: 600,
            l2: Some(L2Stats { i_resent: 4, ..l2 }),
            ..first
        };
        let s = Sample::of(&next, Some((2.0, &first)));
        assert_eq!((s.rx, s.tx, s.resent), (1000.0, 50.0, 3.0));
        // a link port: FRACK in seconds, no round trip
        let port = LinkStats {
            status: Some(LinkStatus { frack: Some(3), ..Default::default() }),
            ..Default::default()
        };
        let s = Sample::of(&port, None);
        assert_eq!((s.t1, s.srtt), (3.0, 0.0));
    }
}
