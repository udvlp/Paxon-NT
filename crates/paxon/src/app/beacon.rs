//! Connection › Beacon: the dialog that starts and ends the core's beacon
//! ([`paxcore::Command::Beacon`]), and the mark in the menu bar while one repeats.

use std::time::Duration;

use jiff::civil::DateTime;
use paxcore::{BEACON_MAX_MINUTES, BEACON_MAX_TEXT, BEACON_MIN_MINUTES, Beacon, BeaconState};
use paxcore::{Command, text::encode};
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
}

impl BeaconDialog {
    /// The beacon as the dialog has it; None while something is missing or wrong.
    fn beacon(&self, root: &Control) -> Option<Beacon> {
        let radio = self.radio.get(controls::selected(root, beacon::CHANNEL)?)?.id.clone();
        let words = |name| controls::combo_text(root, name).trim().to_uppercase();
        let (my_call, destination) = (words(beacon::MY_CALL), words(beacon::DESTINATION));
        ax25::Callsign::parse(&my_call)?;
        ax25::parse_path(&destination)?;
        let text = text_of(root);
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
    }
}

/// The text without blanks and empty lines at its end.
fn text_of(root: &Control) -> String {
    ui::text(root, beacon::TEXT).trim_end().replace("\r\n", "\n")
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
                app.config.run.history.beacon = config::Beacon {
                    port: b.radio.clone(),
                    my_call: b.my_call.clone(),
                    destination: b.destination.clone(),
                    text: b.text.clone(),
                    minutes: minutes(cx.root()),
                    repeat: b.minutes != 0,
                };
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
            last = config::Beacon {
                port: b.radio.clone(),
                my_call: b.my_call.clone(),
                destination: b.destination.clone(),
                text: b.text.clone(),
                minutes: b.minutes,
                repeat: true,
            };
        }
        let radio = self.radio_channels();
        let names: Vec<&str> = radio.iter().map(|r| r.name.as_str()).collect();
        let index = radio.iter().position(|r| r.id == last.port);
        let index = index.or((!radio.is_empty()).then_some(0));
        controls::set_items(&mut root, beacon::CHANNEL, &names, index);
        // the one used last first
        let list = |last: &str, others: Vec<String>| {
            let mut all = vec![last.to_string()];
            all.extend(others);
            let mut seen = std::collections::BTreeSet::new();
            all.retain(|c| !c.is_empty() && seen.insert(c.clone()));
            all
        };
        let calls = list(&last.my_call, self.own_calls());
        let ui = self.config.run.history.ui_destinations.iter().map(|d| d.call.clone());
        let destinations =
            list(&last.destination, DESTINATIONS.map(String::from).into_iter().chain(ui).collect());
        for (name, items) in [(beacon::MY_CALL, calls), (beacon::DESTINATION, destinations)] {
            controls::set_items(&mut root, name, &items, (!items.is_empty()).then_some(0));
        }
        ui::set_text(&mut root, beacon::TEXT, &last.text);
        ui::set_checked(&mut root, beacon::REPEAT, last.repeat);
        ui::set_text(&mut root, beacon::MINUTES, &last.minutes.to_string());
        self.show_beacon_state(&mut root);
        let d = BeaconDialog { radio };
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
