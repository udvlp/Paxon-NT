//! Connection › Beacon: the list of the beacons that repeat, to change them, switch them off and
//! delete them ([`paxcore::Command::PutBeacon`]); from it the dialog that sends a beacon, once or
//! again and again; and the mark in the menu bar while one repeats. One sent under the callsign
//! of PaxNet belongs to it (its settings name no callsign).
//!
//! A core of before knows one beacon, without variables, and does not keep it
//! ([`paxcore::CoreLink::keeps_beacons`]): it is a list of one here.

use std::time::Duration;

use config::{BeaconSettings, MAX_BEACONS};
use jiff::civil::DateTime;
use paxcore::{BEACON_MAX_MINUTES, BEACON_MAX_TEXT, BEACON_MIN_MINUTES, Beacon, BeaconState};
use paxcore::{BeaconInfo, Command, PortId, aprs, text::encode};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{Row, RowCheck, select_row, selected_row};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow};

use i18n::form::{beacon as t, beacons as tl};

use super::dialogs::Dialog;
use super::{App, ui};
use crate::Forms;
use crate::controls;
use crate::forms::beacon::id as beacon;
use crate::forms::beacons::id as list;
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

/// A beacon of the core, as it told it.
pub(super) struct Shown {
    info: BeaconInfo,
    /// When it goes out next and when it went out last, by the clock of this computer.
    next: Option<DateTime>,
    last: Option<DateTime>,
    /// It is one of PaxNet, which is switched off.
    rests: bool,
}

impl Shown {
    fn new(info: BeaconInfo, paxnet: bool) -> Shown {
        let now = jiff::ZonedDateTime::now().datetime();
        let secs = |s: u32| Duration::from_secs(s.into());
        let next = info.next.map(|s| now.checked_add(secs(s)).unwrap_or(now));
        let last = info.last.map(|s| now.checked_sub(secs(s)).unwrap_or(now));
        let rests = info.beacon.call.is_empty() && !paxnet;
        Shown { info, next, last, rests }
    }

    /// Whether it is switched on and does not go out.
    fn fails(&self) -> bool {
        self.info.waiting || self.info.missing.is_some()
    }

    /// "Bake an BEACON alle 30 min, nächste um 14:35".
    fn text(&self) -> String {
        let b = &self.info.beacon;
        if self.info.waiting {
            return i18n::tr!(t::WAITING, &b.destination);
        }
        if let Some(file) = &self.info.missing {
            return i18n::tr!(t::NO_FILE, &b.destination, file);
        }
        i18n::tr!(t::STATE, &b.destination, b.minutes, time(self.next))
    }

    /// Its row in the list. `channels`: their names.
    fn row(&self, call: &str, channels: &[Channel]) -> Row {
        let b = &self.info.beacon;
        let next = match (&self.info.missing, self.next) {
            (_, None) => tl::OFF.text().to_string(),
            _ if self.rests => tl::RESTING.text().to_string(),
            _ if self.info.waiting => tl::WAITING.text().to_string(),
            (Some(file), _) => i18n::tr!(tl::MISSING, file),
            (None, next) => time(next),
        };
        let channel = channels.iter().find(|c| c.id == b.channel || c.radio == b.channel);
        let mut row = Row::new([
            if b.call.is_empty() { call.to_string() } else { b.call.clone() },
            channel.map_or_else(|| b.channel.clone(), |c| c.name.clone()),
            b.destination.clone(),
            b.minutes.to_string(),
            time(self.last),
            next,
            b.text.split_whitespace().collect::<Vec<_>>().join(" "),
        ]);
        row.check = RowCheck::checked(self.next.is_some());
        row
    }
}

fn time(at: Option<DateTime>) -> String {
    at.map(|at| locale::current().format("t", at)).unwrap_or_default()
}

/// The mark for the beacons that go out or should: its text, and whether all do.
fn mark(beacons: &[Shown]) -> Option<(String, bool)> {
    let on: Vec<&Shown> = beacons.iter().filter(|b| b.next.is_some() && !b.rests).collect();
    let bad = on.iter().find(|b| b.fails());
    let text = match (&on[..], bad) {
        ([], _) => return None,
        ([one], _) => one.text(),
        (_, Some(b)) if b.info.waiting => i18n::tr!(t::COUNT_WAITING, on.len()),
        (_, Some(b)) => b.text(),
        (_, None) => i18n::tr!(t::COUNT, on.len(), time(on.iter().filter_map(|b| b.next).min())),
    };
    Some((text, bad.is_none()))
}

/// A radio channel of the list.
#[derive(Clone, Debug)]
struct Channel {
    /// What a beacon names it by, ...
    id: String,
    /// ... and its radio ID, which several devices may share.
    radio: String,
    name: String,
    /// The program sends on it, PaxNet does.
    own: bool,
    of_node: bool,
}

/// The dialog, with the radio channels as they were when it opened.
struct BeaconDialog {
    channels: Vec<Channel>,
    /// The place in `channels` of each entry of its list.
    shown: Vec<usize>,
    /// The callsign that stands for PaxNet.
    node_call: Option<String>,
    /// The beacon being changed; None: a new one.
    changes: Option<(u32, bool)>,
    /// The core knows only one, without variables.
    old_core: bool,
    /// It has an APRS position, not a text.
    aprs: bool,
    /// The destinations offered for a text and for APRS, the one chosen first.
    destinations: [Vec<String>; 2],
}

/// Where the code of the symbol is in the text of a position report. A percent sign there is
/// written as two: it begins no variable.
const SYMBOL_CODE: usize = 19;

fn with_symbol(mut report: String) -> String {
    if report.as_bytes().get(SYMBOL_CODE) == Some(&b'%') {
        report.insert(SYMBOL_CODE, '%');
    }
    report
}

fn read_report(text: &str) -> Option<aprs::Report> {
    let mut text = text.to_string();
    if text.is_ascii() && text.get(SYMBOL_CODE..SYMBOL_CODE + 2) == Some("%%") {
        text.remove(SYMBOL_CODE);
    }
    aprs::Report::read(&text)
}

impl BeaconDialog {
    fn is_of_node(&self, root: &Control) -> bool {
        let call = ax25::Callsign::parse(&controls::combo_text(root, beacon::MY_CALL));
        call.is_some() && call == self.node_call.as_deref().and_then(ax25::Callsign::parse)
    }

    fn channel(&self, root: &Control) -> Option<&Channel> {
        let i = *self.shown.get(controls::selected(root, beacon::CHANNEL)?)?;
        self.channels.get(i)
    }

    /// The channels for the callsign chosen: PaxNet has its own.
    fn show_channels(&mut self, root: &mut Control, chosen: Option<String>) {
        let of_node = self.is_of_node(root);
        let fits = |c: &Channel| if of_node { c.of_node } else { c.own };
        let shown: Vec<usize> =
            (0..self.channels.len()).filter(|&i| fits(&self.channels[i])).collect();
        if chosen.is_none() && shown == self.shown {
            return;
        }
        let chosen = chosen.or_else(|| self.channel(root).map(|c| c.id.clone()));
        self.shown = shown;
        let names: Vec<&str> = self.shown.iter().map(|&i| &self.channels[i].name[..]).collect();
        let at = |by: &dyn Fn(&Channel) -> &String| {
            self.shown.iter().position(|&i| Some(by(&self.channels[i])) == chosen.as_ref())
        };
        let index = at(&|c| &c.id).or_else(|| at(&|c| &c.radio));
        let index = index.or((!names.is_empty()).then_some(0));
        controls::set_items(root, beacon::CHANNEL, &names, index);
    }

    /// The beacon as the dialog has it; None while something is missing or wrong.
    fn beacon(&self, root: &Control) -> Option<BeaconSettings> {
        let channel = self.channel(root)?.id.clone();
        let words = |name| controls::combo_text(root, name).trim().to_uppercase();
        let (mut call, destination) = (words(beacon::MY_CALL), words(beacon::DESTINATION));
        ax25::Callsign::parse(&call)?;
        ax25::parse_path(&destination)?;
        if self.is_of_node(root) {
            call.clear();
        }
        let mut text = if self.aprs { report(root)?.text()? } else { text_of(root) };
        if text.trim().is_empty() || encode(&text).len() > BEACON_MAX_TEXT {
            return None;
        }
        if !self.old_core {
            text = if self.aprs { with_symbol(text) } else { text };
            paxcore::beacon_files(&text).ok()?;
        }
        let minutes = minutes(root);
        let active = self.changes.is_none_or(|(_, active)| active);
        let restart = ui::checked(root, beacon::RESTART);
        Some(BeaconSettings { channel, call, destination, text, minutes, active, restart })
    }

    /// What depends on the entries.
    fn check(&self, root: &mut Control) {
        let ok = self.beacon(root).is_some();
        ui::set_enabled(root, beacon::SEND, ok);
        let repeat = ui::checked(root, beacon::REPEAT);
        for name in [beacon::MINUTES, beacon::MINUTES_UPDOWN, beacon::MINUTES_LABEL] {
            ui::set_enabled(root, name, repeat);
        }
        ui::set_enabled(root, beacon::RESTART, repeat && !self.old_core);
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
    fn entries(&self, root: &Control, b: &BeaconSettings) -> config::Beacon {
        let other = self.destinations[usize::from(!self.aprs)].first().cloned().unwrap_or_default();
        let (destination, aprs_destination) =
            if self.aprs { (other, b.destination.clone()) } else { (b.destination.clone(), other) };
        config::Beacon {
            port: b.channel.clone(),
            my_call: controls::combo_text(root, beacon::MY_CALL).trim().to_uppercase(),
            destination,
            text: text_of(root),
            minutes: b.minutes,
            repeat: ui::checked(root, beacon::REPEAT),
            restart: b.restart,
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
                if let Some((id, _)) = self.changes {
                    app.put_beacon(id, b);
                    return Flow::Close(DialogResult::Ok);
                }
                app.config.run.history.beacon = self.entries(cx.root(), &b);
                if ui::checked(cx.root(), beacon::REPEAT) {
                    app.put_beacon(0, b);
                } else {
                    app.send_beacon(b);
                }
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
            Event::Change(n) if n == beacon::MY_CALL => {
                self.show_channels(cx.root(), None);
                self.check(cx.root());
            }
            Event::Change(_) | Event::Click(_) => self.check(cx.root()),
            _ => {}
        }
        Flow::Continue
    }
}

/// The list of the beacons.
struct BeaconList;

/// The number and the settings of the beacon whose row is selected.
fn selected(app: &App, root: &Control) -> Option<(u32, BeaconSettings)> {
    let row = root.find_list(list::LIST).and_then(selected_row)?;
    app.ui.beacons.get(row).map(|b| (b.info.id, b.info.beacon.clone()))
}

fn check_list(app: &App, root: &mut Control) {
    let one = selected(app, root).is_some();
    ui::set_enabled(root, list::EDIT, one);
    ui::set_enabled(root, list::DELETE, one);
    ui::set_enabled(root, list::NEW, app.ui.beacons.len() < MAX_BEACONS);
}

impl Dialog for BeaconList {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == list::NEW => app.open_beacon_dialog(forms, cx, None),
            Event::Click(n) if n == list::EDIT => app.edit_beacon(forms, cx),
            Event::DoubleClick(n) if n == list::LIST => app.edit_beacon(forms, cx),
            Event::Click(n) if n == list::DELETE => {
                if let Some((id, b)) = selected(app, cx.root()) {
                    app.delete_beacon(id, &b);
                }
            }
            Event::Change(n) | Event::Click(n) if n == list::LIST => {
                // the boxes
                let rows = cx.root().find_list(list::LIST).map_or(&[][..], |l| &l.rows);
                let on: Vec<bool> = rows.iter().map(|r| r.check.is_checked()).collect();
                app.switch_beacons(&on);
                check_list(app, cx.root());
            }
            _ => {}
        }
        Flow::Continue
    }
}

impl App {
    /// Connection › Beacon: the list, also without any beacon.
    pub(super) fn open_beacon(&mut self, forms: &Forms, cx: &mut Context) {
        if !self.core.sends_beacon() {
            self.ui.add_report(i18n::channel::BEACON_OLD_CORE.text().to_string());
            (self.wake)();
            return;
        }
        let Ok(mut root) = forms.live_form(list::FORM, None, cx.fonts()) else { return };
        self.show_beacons(&mut root);
        self.dialogs.show_modal(cx, root, BeaconList);
    }

    fn edit_beacon(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(b) = selected(self, cx.root()) {
            self.open_beacon_dialog(forms, cx, Some(b));
        }
    }

    /// The dialog for a new beacon, with what was entered last, or for `changes`.
    fn open_beacon_dialog(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        changes: Option<(u32, BeaconSettings)>,
    ) {
        let Ok(mut root) = forms.live_form(beacon::FORM, None, cx.fonts()) else { return };
        let old_core = !self.core.keeps_beacons();
        let node_call = self.node_call().filter(|_| !old_core);
        let mut last = self.config.run.history.beacon.clone();
        let mut channels = self.beacon_channels();
        if let Some((_, b)) = &changes {
            entries_of(&mut last, b);
            // (PaxNet that is switched off has no callsign to offer)
            if b.call.is_empty() {
                last.my_call = node_call.clone().unwrap_or_default();
            }
            if let Some(c) = channels.iter_mut().find(|c| c.id == b.channel) {
                // (one that is offered no more, such as one lent, stays chosen)
                match b.call.is_empty() {
                    true => c.of_node = true,
                    false => c.own = true,
                }
            } else {
                // its device is gone, or it is for all with this radio ID
                let id = b.channel.clone();
                let (radio, name) = (id.clone(), id.clone());
                channels.push(Channel { id, radio, name, own: true, of_node: true });
            }
        }
        // the one used last first
        let mut calls = self.own_calls();
        calls.extend(node_call.clone());
        let calls = offered(&last.my_call, calls);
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
        ui::set_checked(&mut root, beacon::RESTART, last.restart && !old_core);
        ui::set_text(&mut root, beacon::MINUTES, &last.minutes.to_string());
        if old_core {
            ui::set_caption(&mut root, beacon::TEXT_HINT, "");
        }
        if changes.is_some() {
            // (one of the list repeats)
            ui::set_enabled(&mut root, beacon::REPEAT, false);
            ui::set_caption(&mut root, beacon::SEND, t::OK.text());
        }
        let mut d = BeaconDialog {
            channels,
            shown: Vec::new(),
            node_call,
            changes: changes.map(|(id, b)| (id, b.active)),
            old_core,
            aprs: last.aprs,
            destinations,
        };
        d.show_channels(&mut root, Some(last.port));
        d.show_mode(&mut root, last.aprs);
        d.check(&mut root);
        self.dialogs.show_modal(cx, root, d);
    }

    /// The callsign PaxNet sends its beacons under; None: it is switched off.
    fn node_call(&self) -> Option<String> {
        let call = self.config.running_paxnet()?.calls().first()?.to_string();
        Some(call.strip_suffix("-0").unwrap_or(&call).to_string())
    }

    /// The radio channels a beacon can go out on, and all of them.
    fn beacon_channels(&self) -> Vec<Channel> {
        let old_core = !self.core.keeps_beacons();
        let air = self.air_channels();
        let own: Vec<PortId> = self.own_channels(air.clone()).iter().map(|c| c.port).collect();
        let node = self.config.running_paxnet();
        let mut all: Vec<Channel> = air
            .into_iter()
            .map(|c| {
                // (those of link devices are PaxNet's only if its settings name them)
                let state = self.model.ports.states.get(&c.port);
                let info = state.and_then(|s| s.info.as_ref()).filter(|_| c.radio.is_none());
                let of_node = node.is_some_and(|n| match info {
                    _ if c.radio.is_some() => n.link_ports.contains(&c.id),
                    Some(i) => !i.is_in(&n.ports_off) && !self.is_lent(c.port),
                    None => false,
                });
                Channel {
                    id: info.filter(|_| !old_core).map_or(c.id.clone(), |i| i.node_id()),
                    radio: c.id,
                    name: c.name,
                    own: own.contains(&c.port),
                    of_node,
                }
            })
            .collect();
        if !old_core {
            let id = BeaconSettings::ALL.to_string();
            let (radio, name) = (id.clone(), t::ALL_CHANNELS.text().to_string());
            all.push(Channel { id, radio, name, own: true, of_node: true });
        }
        all
    }

    /// Channels have got other names (`renamed`: before and now): the beacons on them stay there.
    pub(super) fn beacons_follow(&mut self, renamed: &[(String, String)]) {
        if !self.core.keeps_beacons() {
            return;
        }
        let new = |b: &BeaconSettings| renamed.iter().find(|(old, _)| *old == b.channel);
        let changed: Vec<(u32, BeaconSettings)> = (self.ui.beacons.iter())
            .filter_map(|b| {
                let channel = new(&b.info.beacon)?.1.clone();
                Some((b.info.id, BeaconSettings { channel, ..b.info.beacon.clone() }))
            })
            .collect();
        for (id, b) in changed {
            self.put_beacon(id, b);
        }
    }

    /// The boxes of the list: the beacons that are to be on.
    fn switch_beacons(&mut self, on: &[bool]) {
        let changed = self.ui.beacons.iter().zip(on).filter(|(b, on)| b.next.is_some() != **on);
        let changed: Vec<(u32, BeaconSettings)> = changed
            .map(|(b, on)| (b.info.id, BeaconSettings { active: *on, ..b.info.beacon.clone() }))
            .collect();
        for (id, b) in changed {
            self.put_beacon(id, b);
        }
    }

    fn put_beacon(&mut self, id: u32, b: BeaconSettings) {
        self.core.send(if self.core.keeps_beacons() {
            Command::PutBeacon { id, beacon: b }
        } else {
            Command::Beacon { beacon: b.active.then(|| for_old_core(&b, b.minutes)) }
        });
    }

    /// Once.
    fn send_beacon(&mut self, b: BeaconSettings) {
        self.core.send(if self.core.keeps_beacons() {
            Command::SendBeacon { beacon: b }
        } else {
            Command::Beacon { beacon: Some(for_old_core(&b, 0)) }
        });
    }

    fn delete_beacon(&mut self, id: u32, b: &BeaconSettings) {
        if self.core.keeps_beacons() {
            self.core.send(Command::DeleteBeacon { id });
        } else {
            self.put_beacon(id, BeaconSettings { active: false, ..b.clone() });
        }
    }

    /// The beacons in the open list; its row selected stays, in an empty one the first gets it.
    fn show_beacons(&self, root: &mut Control) {
        let channels = self.beacon_channels();
        let call = self.node_call().unwrap_or_else(|| "PaxNet".into());
        let rows = self.ui.beacons.iter().map(|b| b.row(&call, &channels)).collect();
        if let Some(l) = root.find_list_mut(list::LIST) {
            let row = selected_row(l).or(l.rows.is_empty().then_some(0));
            l.rows = rows;
            let last = l.rows.len().checked_sub(1);
            select_row(l, row.zip(last).map(|(row, last)| row.min(last)));
        }
        check_list(self, root);
    }

    /// The core's beacons have changed or have gone out.
    pub(super) fn beacons_told(&mut self, cx: &mut Context, beacons: Vec<BeaconInfo>) {
        let paxnet = self.config.runs_paxnet();
        let root = cx.find(list::FORM).and_then(|id| cx.get(id));
        let id = root.and_then(|root| selected(self, root)).map(|(id, _)| id);
        self.ui.beacons = beacons.into_iter().map(|b| Shown::new(b, paxnet)).collect();
        // the one selected stays it, also if another window has deleted one before it
        if let Some(row) = self.ui.beacons.iter().position(|b| Some(b.info.id) == id)
            && let Some(root) = cx.find(list::FORM).and_then(|id| cx.get(id))
            && let Some(l) = root.find_list_mut(list::LIST)
        {
            select_row(l, Some(row));
        }
        self.show_beacon_mark(cx);
    }

    /// PaxNet has been switched on or off perhaps: its beacons go out or rest.
    pub(super) fn beacons_may_rest(&mut self, cx: &mut Context) {
        let paxnet = self.config.runs_paxnet();
        for b in &mut self.ui.beacons {
            b.rests = b.info.beacon.call.is_empty() && !paxnet;
        }
        self.show_beacon_mark(cx);
    }

    fn show_beacon_mark(&mut self, cx: &mut Context) {
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            super::menu_marks::show_beacon(root, mark(&self.ui.beacons));
        }
        if let Some(root) = cx.find(list::FORM).and_then(|id| cx.get(id)) {
            self.show_beacons(root);
        }
    }

    /// The same from a core that knows only one; None: none repeats.
    pub(super) fn beacon_told(&mut self, cx: &mut Context, state: Option<BeaconState>) {
        let one = state.map(|s| BeaconInfo {
            id: 1,
            beacon: BeaconSettings {
                channel: s.beacon.radio,
                call: s.beacon.my_call,
                destination: s.beacon.destination,
                text: s.beacon.text,
                minutes: s.beacon.minutes,
                active: true,
                restart: false,
            },
            next: Some(s.next),
            waiting: s.waiting,
            sent: s.sent,
            ..BeaconInfo::default()
        });
        self.beacons_told(cx, one.into_iter().collect());
    }
}

/// For a core that knows only one beacon; `minutes` 0: once.
fn for_old_core(b: &BeaconSettings, minutes: u32) -> Beacon {
    Beacon {
        radio: b.channel.clone(),
        my_call: b.call.clone(),
        destination: b.destination.clone(),
        text: b.text.clone(),
        minutes,
    }
}

/// The entries of the dialog for the beacon `b`, in `last`, those made last.
fn entries_of(last: &mut config::Beacon, b: &BeaconSettings) {
    (last.port, last.my_call) = (b.channel.clone(), b.call.clone());
    (last.minutes, last.repeat, last.restart) = (b.minutes, true, b.restart);
    // a position report, also one that another window has entered
    let report = read_report(&b.text);
    last.aprs = report.is_some();
    let Some(r) = report else {
        last.destination = b.destination.clone();
        last.text = b.text.clone();
        return;
    };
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
}
