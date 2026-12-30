//! View › Follow connection: a window beside the main window that reads along a connection of
//! others ([`crate::follow`]). The core is asked for the frames of the radio channels while it
//! is open, first for those it still has: the connection shows from before the window opened.

use portable::time::Instant;
use std::collections::VecDeque;

use ax25::Callsign;
use paxcore::{Command, OutputKind, RadioId, RecordedFrame, RequestId};
use widgets::Control;
use widgets::console::Buffer;
use widgets::edit::MenuCommand;
use widgets::input::Event;
use widgets::widget::{self, DialogResult, Kind};
use widgets::window::{Context, Flow, FormId};

use i18n::form::follow as t;

use super::boxlist::{line_start, whole_line};
use super::channels::palette_index;
use super::dialogs::Dialog;
use super::heard::channel_of;
use super::recording::{Asking, INTERVAL};
use super::{App, main_window, ui};
use crate::Forms;
use crate::follow::{Entry, Follower, Pair, Transcript, note_pair};
use crate::forms::follow::id as follow;
use crate::forms::main::id as main_win;
use crate::settings_form;
use portable::Every as Ticker;

/// Frames kept, to read another connection from its start.
const MAX_FRAMES: usize = 5000;
/// Connections to choose from.
const MAX_PAIRS: usize = 100;
/// Lines of the monitor looked at above the caret for the header of its frame.
const LOOK_BACK: usize = 200;

/// The window while it is open.
pub(super) struct Follow {
    form: FormId,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    asking: Asking,
    frames: VecDeque<RecordedFrame>,
    /// The connections heard, the newest last (the list shows them the other way round).
    pairs: Vec<Pair>,
    /// The stations whose connection is to show once it is heard; None: any.
    wanted: Option<(Callsign, Callsign)>,
    /// The connection that shows.
    shown: Option<(Follower, Transcript)>,
    /// The time of the last frame by the core's clock, and when it came here.
    newest: Option<(i64, Instant)>,
}

impl Follow {
    /// The one of `pairs` heard last, of the stations wanted.
    fn latest(&self) -> Option<Pair> {
        let is_wanted = |p: &&Pair| self.wanted.as_ref().is_none_or(|(a, b)| p.is_of(a, b));
        self.frames.iter().rev().find_map(|f| {
            let mut one = Vec::new();
            note_pair(&mut one, f);
            let heard = one.first()?;
            self.pairs.iter().find(|p| p.same(heard)).filter(is_wanted).cloned()
        })
    }
}

/// The window's dialog; what it shows is in `Follow`, which the core's answers reach.
struct FollowDialog;

impl Dialog for FollowDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == follow::CONNECTION => app.follow_chosen(cx),
            Event::ContextPopup(n) if n == follow::CONSOLE => {
                let item = widget::MenuItem {
                    name: main_win::COPY.into(),
                    caption: i18n::form::main::COPY.text().into(),
                    enabled: cx
                        .root()
                        .find(follow::CONSOLE)
                        .and_then(|c| c.console())
                        .is_some_and(|b| b.selection().is_some()),
                    ..widget::MenuItem::default()
                };
                let menu = widget::PopupMenu {
                    name: main_win::CHANNEL_POPUP.into(),
                    images: None,
                    items: vec![item],
                };
                let (x, y) = cx.context_point();
                cx.popup_menu(menu, x, y);
            }
            Event::Click(n) if n == main_win::COPY => {
                cx.input_command(follow::CONSOLE, MenuCommand::Copy);
            }
            _ => {}
        }
        Flow::Continue
    }

    /// Its place and size are kept for the next time.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.ui.follow = None;
        app.config.run.windows.follow = main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::FOLLOW_CONNECTION, false);
        }
    }
}

/// The two stations of a header of the monitor, "[14:05:33.120 000: DG1FAZ > DB0ABC v DB0XY*
/// I21^]"; None for a UI frame, which belongs to no connection.
fn stations_of(header: &str) -> Option<(Callsign, Callsign)> {
    let (before, after) =
        header.strip_prefix('[')?.trim_end().strip_suffix(']')?.split_once(" > ")?;
    let mut after = after.split(' ');
    let stations = (Callsign::parse(before.rsplit(' ').next()?)?, Callsign::parse(after.next()?)?);
    let ui = |w: &str| matches!(w, "UI+" | "UI-" | "UI^" | "UIv");
    (!after.any(ui)).then_some(stations)
}

/// The stations of the frame of the monitor `buf` that line `y` belongs to.
fn stations_at(buf: &Buffer, mut y: i32) -> Option<(Callsign, Callsign)> {
    let header = [OutputKind::MonitorRx, OutputKind::MonitorTx].map(palette_index);
    for _ in 0..LOOK_BACK {
        if y < 0 {
            return None;
        }
        y = line_start(buf, y);
        if buf.cells(y as usize).first().is_some_and(|c| header.contains(&c.1)) {
            return stations_of(&whole_line(buf, y));
        }
        y -= 1;
    }
    None
}

impl App {
    /// View › Follow connection: opens or closes the window.
    pub(super) fn toggle_follow(&mut self, forms: &Forms, cx: &mut Context) {
        match &self.ui.follow {
            Some(f) => cx.close(f.form, DialogResult::Cancel),
            None => self.open_follow(forms, cx, None),
        }
    }

    /// The monitor's menu: the connection of the frame at the caret of `console`.
    pub(super) fn follow_at_caret(&mut self, forms: &Forms, cx: &mut Context, console: &str) {
        let Some(stations) = self.monitor_stations(cx, console) else { return };
        let Some(f) = &mut self.ui.follow else {
            return self.open_follow(forms, cx, Some(stations));
        };
        let form = f.form;
        f.wanted = Some(stations);
        f.shown = None;
        let latest = f.latest();
        cx.bring_to_front(form);
        self.follow_pair(cx, latest);
        self.follow_list(cx);
    }

    /// The stations of the frame at the caret of the monitor, if `console` shows it.
    pub(super) fn monitor_stations(
        &self,
        cx: &mut Context,
        console: &str,
    ) -> Option<(Callsign, Callsign)> {
        if console != super::MONITOR_VIEW && console != super::console_name(0) {
            return None;
        }
        let fonts = cx.fonts();
        let c = cx.root().find(console)?;
        let view = c.console_view(fonts);
        let buf = c.console()?;
        stations_at(buf, buf.caret(&view).1)
    }

    fn open_follow(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        wanted: Option<(Callsign, Callsign)>,
    ) {
        if !self.core.records_frames() {
            self.ui.add_report(i18n::channel::FOLLOW_OLD_CORE.text().to_string());
            (self.wake)();
            return;
        }
        let Ok(mut form) = forms.load(follow::FORM, cx.fonts()) else { return };
        let p = self.config.run.windows.follow;
        main_window::restore_position(&mut form, p, 320, cx.fonts());
        self.follow_style(&mut form);
        form.layout(cx.fonts());
        let id = self.dialogs.show(cx, form, FollowDialog);
        let wake = self.wake.clone();
        self.ui.follow = Some(Follow {
            form: id,
            _ticker: Ticker::start("follow", INTERVAL, move || wake()),
            // (from the first frame the core has)
            asking: Asking::after(Some(0)),
            frames: VecDeque::new(),
            pairs: Vec::new(),
            wanted,
            shown: None,
            newest: None,
        });
        self.follow_pair(cx, None);
        self.follow_wake(cx);
    }

    /// The font and colours of the consoles.
    fn follow_style(&self, root: &mut Control) {
        let d = &self.config.display;
        let (face, height) = settings_form::console_font(d.font_percent as i64, d.modern_font);
        let Some(c) = root.find_mut(follow::CONSOLE) else { return };
        c.font.name = face.into();
        c.font.height = height as i32;
        if c.console().is_none() {
            if let Kind::Console(k) = &mut c.kind {
                k.rows = self.config.general.console_rows as usize;
            }
            c.set_console(Some(main_window::console_buffer(&self.config)));
        }
        main_window::output_colors(c, &d.colors);
    }

    /// The settings of the display have changed.
    pub(super) fn follow_restyle(&self, cx: &mut Context) {
        let Some(f) = &self.ui.follow else { return };
        let fonts = cx.fonts();
        if let Some(root) = cx.get(f.form) {
            self.follow_style(root);
            root.layout(fonts);
        }
    }

    /// Another core: what it heard is something else.
    pub(super) fn follow_clear(&mut self, cx: &mut Context) {
        let Some(f) = &mut self.ui.follow else { return };
        f.asking = Asking::after(Some(0));
        f.frames.clear();
        f.pairs.clear();
        (f.wanted, f.newest) = (None, None);
        self.follow_pair(cx, None);
        self.follow_list(cx);
    }

    /// At each wake of the event loop: asks the core for the frames since the last answer;
    /// frames that are missing for long will not come any more.
    pub(super) fn follow_wake(&mut self, cx: &mut Context) {
        let Some(f) = &self.ui.follow else { return };
        let now = Instant::now();
        if !f.asking.due(now) {
            return;
        }
        let request = self.new_request();
        let Some(f) = &mut self.ui.follow else { return };
        let after = f.asking.ask(now, request);
        let mut entries = Vec::new();
        if let (Some((at, since)), Some((follower, _))) = (f.newest, &mut f.shown) {
            follower.passed(at + since.elapsed().as_millis() as i64, &mut entries);
        }
        self.core.send(Command::Frames { request, after });
        self.follow_write(cx, &entries);
    }

    /// The core's answer.
    pub(super) fn follow_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        last: u32,
        frames: &[RecordedFrame],
    ) {
        let Some(f) = &mut self.ui.follow else { return };
        if !f.asking.answered(request, last) {
            return;
        }
        let (mut entries, mut changed) = (Vec::new(), false);
        for r in frames {
            f.newest = Some((r.at, Instant::now()));
            changed |= note_pair(&mut f.pairs, r);
            if let Some((follower, _)) = &mut f.shown {
                entries.extend(follower.frame(r));
            }
            if f.frames.len() == MAX_FRAMES {
                f.frames.pop_front();
            }
            f.frames.push_back(r.clone());
        }
        while f.pairs.len() > MAX_PAIRS {
            let shown = f.shown.as_ref().map(|s| &s.0.pair);
            let oldest = f.pairs.iter().position(|p| !shown.is_some_and(|s| p.same(s)));
            f.pairs.remove(oldest.unwrap_or(0));
        }
        let latest = if f.shown.is_none() { f.latest() } else { None };
        self.follow_write(cx, &entries);
        if latest.is_some() {
            self.follow_pair(cx, latest);
            changed = true;
        }
        if changed {
            self.follow_list(cx);
        }
    }

    /// The connections to choose from, the newest first; the one that shows is selected.
    fn follow_list(&self, cx: &mut Context) {
        let Some(f) = &self.ui.follow else { return };
        let channels = self.radio_channels();
        let name = |p: &Pair| match channel_of(&channels, p.port, RadioId::Port(p.radio)) {
            Some(i) => format!("{} \u{2013} {} ({})", p.from, p.to, channels[i].name),
            None => format!("{} \u{2013} {}", p.from, p.to),
        };
        let items: Vec<String> = f.pairs.iter().rev().map(name).collect();
        let shown = f.shown.as_ref().map(|s| &s.0.pair);
        let index = shown.and_then(|s| f.pairs.iter().rev().position(|p| p.same(s)));
        if let Some(root) = cx.get(f.form) {
            crate::controls::set_items(root, follow::CONNECTION, &items, index);
        }
    }

    /// Another connection chosen from the list.
    fn follow_chosen(&mut self, cx: &mut Context) {
        let index = crate::controls::selected(cx.root(), follow::CONNECTION);
        let Some(f) = &mut self.ui.follow else { return };
        let pair = index.and_then(|i| f.pairs.iter().rev().nth(i)).cloned();
        let Some(pair) = pair else { return };
        f.wanted = None;
        self.follow_pair(cx, Some(pair));
    }

    /// The console with the connection `pair` from the frames there are; None: none yet.
    fn follow_pair(&mut self, cx: &mut Context, pair: Option<Pair>) {
        let Some(f) = &mut self.ui.follow else { return };
        let mut entries = Vec::new();
        f.shown = pair.map(|p| {
            let mut follower = Follower::new(p.clone());
            entries.extend(f.frames.iter().flat_map(|r| follower.frame(r)));
            (follower, Transcript::new(p))
        });
        let nothing = f.shown.is_none();
        if let Some(c) = cx.get(f.form).and_then(|r| r.find_mut(follow::CONSOLE)) {
            c.set_console(Some(main_window::console_buffer(&self.config)));
            main_window::output_colors(c, &self.config.display.colors);
            if nothing && let Some(buf) = c.console_mut() {
                buf.text_color = palette_index(OutputKind::Info);
                buf.write(&format!("[{}]\r\n", t::NONE.text()));
            }
        }
        self.follow_write(cx, &entries);
    }

    /// What the frames brought, at the end of the console.
    fn follow_write(&mut self, cx: &mut Context, entries: &[Entry]) {
        let Some(f) = &mut self.ui.follow else { return };
        let Some((_, transcript)) = &mut f.shown else { return };
        let buf =
            cx.get(f.form).and_then(|r| r.find_mut(follow::CONSOLE)).and_then(|c| c.console_mut());
        let Some(buf) = buf.filter(|_| !entries.is_empty()) else { return };
        let locale = locale::current();
        let time = |at: i64| {
            let at = jiff::Timestamp::from_millisecond(at).unwrap_or_default();
            locale.format("tt", jiff::tz::TimeZone::system().to_datetime(at))
        };
        for e in entries {
            for (kind, text) in transcript.write(e, time) {
                buf.text_color = palette_index(kind);
                buf.write(&text.replace('\n', "\r\n"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stations_of_a_header() {
        let is =
            |header: &str| stations_of(header).map(|(a, b)| format!("{a} {b}")).unwrap_or_default();
        assert_eq!(is("[000: DG1FAZ-1 > DB0ABC v DB0XY* I21^]"), "DG1FAZ-1 DB0ABC");
        assert_eq!(is("[DG1FAZ > DB0ABC RR2-]  "), "DG1FAZ DB0ABC");
        assert_eq!(is("[14:05:33.120 102: DG1FAZ > DB0ABC SABM+ DAMA]"), "DG1FAZ DB0ABC");
        assert_eq!(is("[000: DG1FAZ > CQ v DB0XY* UI^]"), "");
        assert_eq!(is("[000: DG1FAZ > CQ UIv BIN4 IP]"), "");
        assert_eq!(is("a > b"), "");
    }

    #[test]
    fn the_frame_at_the_caret() {
        let mut buf = Buffer::new(40, 20);
        let mut line = |kind, s: &str| {
            buf.text_color = palette_index(kind);
            buf.write(&format!("{s}\r\n"));
        };
        line(OutputKind::MonitorLocal, "Kanal");
        line(OutputKind::MonitorRx, "[000: DG1FAZ > DB0ABC v DB0XY* DB0ZZ-10* I21^]");
        line(OutputKind::MonitorText, "[A > B]");
        line(OutputKind::MonitorText, "");
        line(OutputKind::MonitorTx, "[000: DB0ABC > DG1FAZ-2 RR2^]");
        let is = |y| stations_at(&buf, y).map(|(a, b)| format!("{a} {b}"));
        // (the cursor is on line 19, the header of the first frame wrapped)
        assert_eq!(is(18), Some("DB0ABC DG1FAZ-2".into()));
        for y in 14..18 {
            assert_eq!(is(y), Some("DG1FAZ DB0ABC".into()), "{y}");
        }
        assert_eq!(is(13), None);
    }
}
