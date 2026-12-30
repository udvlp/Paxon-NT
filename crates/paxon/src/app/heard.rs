//! The stations heard: a list below the channel bar while the monitor is the active channel
//! (its console is above then). The core keeps it and is asked for it only meanwhile.

use portable::time::{Duration, Instant};

use jiff::civil::DateTime;
use paxcore::{Command, HeardStation, PortId, RadioId};
use widgets::lists::{self, Row};
use widgets::window::Context;

use super::{App, RadioChannel};
use crate::Forms;
use crate::forms::main::id as main_win;
use portable::Every as Ticker;

/// How often the core is asked.
const INTERVAL: Duration = Duration::from_secs(1);

/// The list as the core told it last.
#[derive(Default)]
pub(super) struct Heard {
    /// Wakes the event loop; None while the list does not show.
    ticker: Option<Ticker>,
    asked: Option<Instant>,
    revision: u32,
    /// With the local time each was heard.
    stations: Vec<(HeardStation, DateTime)>,
}

/// A station to connect to from the list.
pub(super) struct HeardTarget {
    /// "CALL DIGI DIGI": the digipeaters it was heard through, the nearest one first.
    pub(super) path: String,
    pub(super) port: PortId,
    radio: RadioId,
}

impl HeardTarget {
    fn of(s: &HeardStation) -> HeardTarget {
        let via = s.via.iter().rev().map(String::as_str);
        let path: Vec<&str> = std::iter::once(s.call.as_str()).chain(via).collect();
        HeardTarget { path: path.join(" "), port: s.port, radio: RadioId::Port(s.radio) }
    }

    /// The place of its radio channel in `channels` ([`channel_of`]).
    pub(super) fn channel(&self, channels: &[RadioChannel]) -> Option<usize> {
        channel_of(channels, self.port, self.radio)
    }
}

/// The place of the radio channel of `radio` on `port` in `channels`: that of a device with
/// one radio port is the device's.
pub(super) fn channel_of(channels: &[RadioChannel], port: PortId, radio: RadioId) -> Option<usize> {
    let on_port = |c: &RadioChannel| c.port == port;
    channels
        .iter()
        .position(|c| on_port(c) && c.radio == Some(radio))
        .or_else(|| channels.iter().position(on_port))
}

/// The time of day, before today with the date.
pub(super) fn time_text(at: DateTime, now: DateTime, locale: &locale::Locale) -> String {
    locale.format(if at.date() == now.date() { "tt" } else { "ddddd, t" }, at)
}

impl App {
    /// At each wake of the event loop, and when the channel changes: asks the core while the
    /// list shows.
    pub(super) fn heard_wake(&mut self, _cx: &mut Context) {
        if self.model.active != 0 {
            self.ui.heard.ticker = None;
            self.ui.heard.asked = None;
            return;
        }
        if self.ui.heard.ticker.is_none() {
            let wake = self.wake.clone();
            self.ui.heard.ticker = Ticker::start("heard", INTERVAL, move || wake());
        }
        // (the thread's ticks come a little early or late)
        let now = Instant::now();
        if self.ui.heard.asked.is_none_or(|t| now + INTERVAL / 4 >= t + INTERVAL) {
            self.ui.heard.asked = Some(now);
            let request = self.new_request();
            let revision = self.ui.heard.revision;
            self.core.send(Command::Heard { request, revision });
        }
    }

    /// The core's answer; None: the list is as before.
    pub(super) fn heard_told(
        &mut self,
        cx: &mut Context,
        revision: u32,
        stations: Option<Vec<HeardStation>>,
    ) {
        if let Some(stations) = stations {
            let now = jiff::ZonedDateTime::now().datetime();
            let before = std::mem::take(&mut self.ui.heard.stations);
            let at = |s: &HeardStation| {
                let at = now.checked_sub(Duration::from_secs(s.ago.into())).unwrap_or(now);
                // `ago` is in whole seconds: a time shown stays, not a second more or less
                let same = |b: &HeardStation| {
                    (&b.call, b.port, b.radio, b.frames) == (&s.call, s.port, s.radio, s.frames)
                };
                let known = before.iter().find(|(b, _)| same(b)).map(|(_, t)| *t);
                known
                    .filter(|t| t.duration_since(at).unsigned_abs() < Duration::from_secs(2))
                    .unwrap_or(at)
            };
            self.ui.heard.revision = revision;
            self.ui.heard.stations = stations
                .into_iter()
                .map(|s| {
                    let at = at(&s);
                    (s, at)
                })
                .collect();
        }
        self.show_heard(cx);
    }

    /// Another core: its stations are others.
    pub(super) fn heard_clear(&mut self, cx: &mut Context) {
        self.ui.heard = Heard::default();
        self.show_heard(cx);
    }

    /// The rows of the list; the station selected stays so.
    fn show_heard(&self, cx: &mut Context) {
        let channels = self.radio_channels();
        let (now, locale) = (jiff::ZonedDateTime::now().datetime(), locale::current());
        let row = |(s, at): &(HeardStation, DateTime)| {
            let channel = HeardTarget::of(s).channel(&channels).map(|i| channels[i].name.clone());
            let via = if s.via.is_empty() {
                i18n::channel::HEARD_DIRECT.text().to_string()
            } else {
                format!("via {}", s.via.join(" "))
            };
            let signal = s.signal.map(|g| match g.quality {
                // (a receiver on AXUDP that does not tell it)
                0 => format!("{} dB", g.level),
                q => i18n::tr!(i18n::channel::HEARD_SIGNAL, g.level, format!("{q}\u{a0}%")),
            });
            Row::new([
                s.call.clone(),
                time_text(*at, now, &locale),
                channel.unwrap_or_default(),
                via,
                s.frames.to_string(),
                signal.unwrap_or_default(),
            ])
        };
        let rows: Vec<Row> = self.ui.heard.stations.iter().map(row).collect();
        let Some(lv) = cx
            .find(main_win::FORM)
            .and_then(|id| cx.get(id))
            .and_then(|r| r.find_list_mut(main_win::HEARD))
        else {
            return;
        };
        if lv.rows.iter().map(|r| &r.cells).eq(rows.iter().map(|r| &r.cells)) {
            return;
        }
        // a station is on one radio channel only once
        let key = |r: &Row| (r.cells[0].clone(), r.cells[2].clone());
        let selected = lists::selected_row(lv).and_then(|i| lv.rows.get(i)).map(key);
        let top = lv.top;
        lv.rows = rows;
        let selected = selected.and_then(|k| lv.rows.iter().position(|r| key(r) == k));
        if selected.is_some() {
            lists::select_row(lv, selected);
        }
        lv.top = top.min(lv.rows.len().saturating_sub(1));
    }

    /// The station in row `row` of the list.
    pub(super) fn heard_target(&self, row: usize) -> Option<HeardTarget> {
        self.ui.heard.stations.get(row).map(|(s, _)| HeardTarget::of(s))
    }

    /// A double click or Enter on a station: the connect dialog with it; the connect takes the
    /// next free channel.
    pub(super) fn connect_heard(&mut self, forms: &Forms, cx: &mut Context) {
        let selected = cx.root().find_list(main_win::HEARD).and_then(lists::selected_row);
        if let Some(target) = selected.and_then(|i| self.heard_target(i)) {
            self.open_connect_to(forms, cx, Some(&target));
        }
    }
}
