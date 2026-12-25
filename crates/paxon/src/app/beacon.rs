//! Connection › Beacon: the dialog that starts and ends the core's beacon
//! ([`paxcore::Command::Beacon`]), and the mark in the menu bar while one repeats.

use std::time::Duration;

use jiff::civil::DateTime;
use paxcore::{BEACON_MAX_MINUTES, BEACON_MAX_TEXT, BEACON_MIN_MINUTES, Beacon, BeaconState};
use paxcore::{Command, aprs, text::encode};
use widgets::Control;
use widgets::input::Event;
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::form::beacon as t;

use super::dialogs::Dialog;
use super::{App, RadioChannel, ui};
use crate::Forms;
use crate::controls;
use crate::forms::beacon::id as beacon;
use crate::forms::main::id as main_win;

/// Destinations offered besides those of the monitor's.
const DESTINATIONS: [&str; 2] = ["BEACON", "CQ"];

/// Destinations of APRS: the general one (Paxon has no registered identifier of its own), then
/// the digipeaters any of which may take it.
const APRS_DESTINATIONS: [&str; 3] = ["APRS WIDE2-1", "APRS WIDE1-1 WIDE2-1", "APRS"];

/// The symbols offered; others can be typed in.
const SYMBOLS: [(&str, i18n::Id); 11] = {
    use i18n::aprs as s;
    [
        ("/-", s::SYMBOL_HOUSE),
        ("/>", s::SYMBOL_CAR),
        ("/v", s::SYMBOL_VAN),
        ("/R", s::SYMBOL_CAMPER),
        ("/<", s::SYMBOL_MOTORCYCLE),
        ("/b", s::SYMBOL_BICYCLE),
        ("/[", s::SYMBOL_PERSON),
        ("/s", s::SYMBOL_SHIP),
        ("/#", s::SYMBOL_DIGI),
        ("/&", s::SYMBOL_GATEWAY),
        ("/r", s::SYMBOL_REPEATER),
    ]
};

/// The beacon that repeats, as the core told it.
pub(super) struct Running {
    state: BeaconState,
    /// When it goes out next, by the clock of this computer.
    next: DateTime,
}

impl Running {
    fn new(state: BeaconState) -> Running {
        let now = jiff::ZonedDateTime::now().datetime();
        let next = now.checked_add(Duration::from_secs(state.next.into())).unwrap_or(now);
        Running { state, next }
    }

    /// "Bake an BEACON alle 30 Minuten, nächste um 14:35".
    fn text(&self) -> String {
        let b = &self.state.beacon;
        if self.state.waiting {
            return i18n::tr!(t::WAITING, &b.destination);
        }
        let at = locale::current().format("t", self.next);
        i18n::tr!(t::STATE, &b.destination, b.minutes, at)
    }
}

/// The dialog, with the radio channels of its list as they were when it opened.
struct BeaconDialog {
    radio: Vec<RadioChannel>,
    /// It has an APRS position, not a text.
    aprs: bool,
    /// The destinations offered for a text and for APRS, the one chosen first.
    destinations: [Vec<String>; 2],
}

impl BeaconDialog {
    /// The beacon as the dialog has it; None while something is missing or wrong.
    fn beacon(&self, root: &Control) -> Option<Beacon> {
        let radio = self.radio.get(controls::selected(root, beacon::CHANNEL)?)?.id.clone();
        let words = |name| controls::combo_text(root, name).trim().to_uppercase();
        let (my_call, destination) = (words(beacon::MY_CALL), words(beacon::DESTINATION));
        ax25::Callsign::parse(&my_call)?;
        ax25::parse_path(&destination)?;
        let text = if self.aprs { report(root)?.text()? } else { text_of(root) };
        if text.trim().is_empty() || encode(&text).len() > BEACON_MAX_TEXT {
            return None;
        }
        let minutes = if ui::checked(root, beacon::REPEAT) { minutes(root) } else { 0 };
        Some(Beacon { radio, my_call, destination, text, minutes })
    }

    /// What depends on the entries.
    fn check(&self, root: &mut Control) {
        let ok = self.beacon(root).is_some();
        ui::set_enabled(root, beacon::SEND, ok);
        let repeat = ui::checked(root, beacon::REPEAT);
        for name in [beacon::MINUTES, beacon::MINUTES_UPDOWN, beacon::MINUTES_LABEL] {
            ui::set_enabled(root, name, repeat);
        }
        let length = encode(&text_of(root)).len();
        ui::set_caption(root, beacon::LENGTH, &i18n::tr!(t::LENGTH, length, BEACON_MAX_TEXT));
        let length = comment_of(root).len();
        let text = i18n::tr!(t::LENGTH, length, aprs::MAX_COMMENT);
        ui::set_caption(root, beacon::COMMENT_LENGTH, &text);
        // the position understood and what goes out
        let preview = match report(root) {
            Some(r) => {
                let place = format!("{} ({})", r.place(), aprs::locator(r.lat, r.lon));
                r.text().map(|t| format!("{place}\n{t}")).unwrap_or(place)
            }
            None => t::PLACE_HINT.text().to_string(),
        };
        ui::set_caption(root, beacon::PREVIEW, &preview);
    }

    /// Text or APRS position: its page and its destinations.
    fn show_mode(&mut self, root: &mut Control, aprs: bool) {
        ui::set_checked(root, beacon::TEXT_MODE, !aprs);
        ui::set_checked(root, beacon::APRS_MODE, aprs);
        if let Some(pages) = root.find_mut(beacon::PAGES) {
            pages.set_active_page(if aprs { beacon::APRS_PAGE } else { beacon::TEXT_PAGE });
        }
        if aprs != self.aprs {
            let last = controls::combo_text(root, beacon::DESTINATION).trim().to_uppercase();
            let list = &mut self.destinations[usize::from(self.aprs)];
            *list = offered(&last, std::mem::take(list));
        }
        self.aprs = aprs;
        let list = &self.destinations[usize::from(aprs)];
        // (the first item again would leave the text as it is)
        controls::set_items(root, beacon::DESTINATION, list, None);
        controls::set_selected(root, beacon::DESTINATION, (!list.is_empty()).then_some(0));
    }

    /// The entries, for the next time.
    fn entries(&self, root: &Control, b: &Beacon) -> config::Beacon {
        let other = self.destinations[usize::from(!self.aprs)].first().cloned().unwrap_or_default();
        let (destination, aprs_destination) =
            if self.aprs { (other, b.destination.clone()) } else { (b.destination.clone(), other) };
        config::Beacon {
            port: b.radio.clone(),
            my_call: b.my_call.clone(),
            destination,
            text: text_of(root),
            minutes: minutes(root),
            repeat: b.minutes != 0,
            aprs: self.aprs,
            aprs_destination,
            place: ui::text(root, beacon::PLACE).trim().to_string(),
            symbol: symbol_of(root),
            comment: ui::text(root, beacon::COMMENT).trim().to_string(),
        }
    }
}

/// The text without blanks and empty lines at its end.
fn text_of(root: &Control) -> String {
    ui::text(root, beacon::TEXT).trim_end().replace("\r\n", "\n")
}

/// `last` in front of the others, each once.
fn offered(last: &str, others: Vec<String>) -> Vec<String> {
    let mut all = vec![last.to_string()];
    all.extend(others);
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|c| !c.is_empty() && seen.insert(c.clone()));
    all
}

/// The two characters of the symbol before its name.
fn symbol_of(root: &Control) -> String {
    let text = controls::combo_text(root, beacon::SYMBOL);
    text.split_whitespace().next().unwrap_or_default().to_string()
}

/// The comment as it goes out.
fn comment_of(root: &Control) -> String {
    aprs::ascii(ui::text(root, beacon::COMMENT).trim())
}

/// The position report; None without a place.
fn report(root: &Control) -> Option<aprs::Report> {
    let (lat, lon) = aprs::place(&ui::text(root, beacon::PLACE))?;
    Some(aprs::Report { lat, lon, symbol: symbol_of(root), comment: comment_of(root) })
}

fn minutes(root: &Control) -> u32 {
    let (min, max) = (BEACON_MIN_MINUTES.into(), BEACON_MAX_MINUTES.into());
    controls::read_number(root, beacon::MINUTES, 10, min, max) as u32
}

impl Dialog for BeaconDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == beacon::SEND => {
                let Some(b) = self.beacon(cx.root()) else { return Flow::Continue };
                app.config.run.history.beacon = self.entries(cx.root(), &b);
                app.core.send(Command::Beacon { beacon: Some(b) });
                return Flow::Close(DialogResult::Ok);
            }
            Event::Click(n) if n == beacon::END => {
                app.core.send(Command::Beacon { beacon: None });
                return Flow::Close(DialogResult::Ok);
            }
            Event::Exit(n) if n == beacon::MINUTES => {
                let n = minutes(cx.root()).to_string();
                ui::set_text(cx.root(), beacon::MINUTES, &n);
            }
            Event::Click(n) if n == beacon::TEXT_MODE || n == beacon::APRS_MODE => {
                self.show_mode(cx.root(), n == beacon::APRS_MODE);
                self.check(cx.root());
            }
            Event::Change(_) | Event::Click(_) => self.check(cx.root()),
            _ => {}
        }
        Flow::Continue
    }
}

impl App {
    /// Connection › Beacon.
    pub(super) fn open_beacon(&mut self, forms: &Forms, cx: &mut Context) {
        if !self.core.sends_beacon() {
            self.ui.add_report(i18n::channel::BEACON_OLD_CORE.text().to_string());
            (self.wake)();
            return;
        }
        let Ok(mut root) = forms.live_form(beacon::FORM, None, cx.fonts()) else { return };
        let mut last = self.config.run.history.beacon.clone();
        if let Some(r) = &self.ui.beacon {
            let b = &r.state.beacon;
            (last.port, last.my_call) = (b.radio.clone(), b.my_call.clone());
            (last.minutes, last.repeat) = (b.minutes, true);
            // a position report, also one that another window has started
            let report = aprs::Report::read(&b.text);
            last.aprs = report.is_some();
            if let Some(r) = report {
                last.aprs_destination = b.destination.clone();
                let same = aprs::place(&last.place).is_some_and(|(lat, lon)| {
                    let mine = aprs::Report { lat, lon, ..r.clone() };
                    mine.text() == r.text()
                });
                if !same {
                    last.place = r.place();
                }
                if aprs::ascii(&last.comment) != r.comment {
                    last.comment = r.comment;
                }
                last.symbol = r.symbol;
            } else {
                last.destination = b.destination.clone();
                last.text = b.text.clone();
            }
        }
        let radio = self.own_channels(self.air_channels());
        let names: Vec<&str> = radio.iter().map(|r| r.name.as_str()).collect();
        let index = radio.iter().position(|r| r.id == last.port);
        let index = index.or((!radio.is_empty()).then_some(0));
        controls::set_items(&mut root, beacon::CHANNEL, &names, index);
        // the one used last first
        let calls = offered(&last.my_call, self.own_calls());
        controls::set_items(&mut root, beacon::MY_CALL, &calls, (!calls.is_empty()).then_some(0));
        let monitor = self.config.run.history.ui_destinations.iter().map(|d| d.call.clone());
        let others = DESTINATIONS.map(String::from).into_iter().chain(monitor).collect();
        let destinations = [
            offered(&last.destination, others),
            offered(&last.aprs_destination, APRS_DESTINATIONS.map(String::from).to_vec()),
        ];
        let mut symbols: Vec<String> =
            SYMBOLS.iter().map(|(s, name)| format!("{s} {}", name.text())).collect();
        let index = SYMBOLS.iter().position(|(s, _)| *s == last.symbol).unwrap_or_else(|| {
            symbols.insert(0, last.symbol.clone());
            0
        });
        controls::set_items(&mut root, beacon::SYMBOL, &symbols, Some(index));
        ui::set_text(&mut root, beacon::PLACE, &last.place);
        ui::set_text(&mut root, beacon::COMMENT, &last.comment);
        ui::set_text(&mut root, beacon::TEXT, &last.text);
        ui::set_checked(&mut root, beacon::REPEAT, last.repeat);
        ui::set_text(&mut root, beacon::MINUTES, &last.minutes.to_string());
        self.show_beacon_state(&mut root);
        let mut d = BeaconDialog { radio, aprs: last.aprs, destinations };
        d.show_mode(&mut root, last.aprs);
        d.check(&mut root);
        self.dialogs.show_modal(cx, root, d);
    }

    /// Whether one repeats, in the dialog.
    fn show_beacon_state(&self, root: &mut Control) {
        let text = self.ui.beacon.as_ref().map(Running::text).unwrap_or_default();
        ui::set_caption(root, beacon::STATE, &text);
        ui::set_enabled(root, beacon::END, self.ui.beacon.is_some());
    }

    /// The core's beacon has been started, has gone out or has been ended; None also for
    /// another core whose state is not told yet.
    pub(super) fn beacon_told(&mut self, cx: &mut Context, state: Option<BeaconState>) {
        self.ui.beacon = state.map(Running::new);
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            let running = self.ui.beacon.as_ref().map(|r| (r.text(), !r.state.waiting));
            super::menu_marks::show_beacon(root, running);
        }
        if let Some(root) = cx.find(beacon::FORM).and_then(|id| cx.get(id)) {
            self.show_beacon_state(root);
        }
    }
}
