//! Connection › Beacon.

use super::*;
use crate::controls;
use crate::forms::beacon::id as beacon;
use crate::forms::beacons::id as list;
use config::{BeaconSettings, DeviceKind, NodeSettings};
use paxcore::BeaconInfo;

fn mark(r: &mut Rig) -> widgets::widget::MenuItem {
    let main = r.main;
    let mut mark = None;
    r.root(main).for_each_item_mut(&mut |i| {
        if i.name == main_win::BEACON_MARK {
            mark = Some(i.clone());
        }
    });
    mark.expect("the mark")
}

fn ready(name: &str, id: &str) -> crate::app::PortState {
    let info = paxcore::PortInfo {
        name: name.into(),
        id: id.into(),
        ready_text: String::new(),
        ..Default::default()
    };
    let status = paxcore::DeviceStatus::Ready;
    crate::app::PortState { status, detail: String::new(), info: Some(info) }
}

fn shot(r: &mut Rig, d: FormId, name: &str) {
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        let fonts = crate::resources::fonts();
        r.root(d).render(&fonts).save_png(Path::new(&dir).join(name)).unwrap();
    }
}

/// The commands about beacons since the last look.
fn sent(r: &Rig) -> Vec<Command> {
    let about = |c: &Command| {
        use Command::{Beacon, DeleteBeacon, PutBeacon, SendBeacon};
        matches!(c, Beacon { .. } | DeleteBeacon { .. } | PutBeacon { .. } | SendBeacon { .. })
    };
    r.core.take_sent().into_iter().filter(about).collect()
}

fn change(r: &mut Rig, d: FormId, n: &str, text: &str) {
    ui::set_text(r.root(d), n, text);
    r.event(d, AppEvent::Control(Event::Change(n.into())));
}

fn info(id: u32, beacon: &BeaconSettings) -> BeaconInfo {
    let next = beacon.active.then_some(600);
    BeaconInfo { id, beacon: beacon.clone(), next, sent: 1, ..BeaconInfo::default() }
}

fn row(r: &mut Rig, d: FormId, i: usize) -> widgets::lists::Row {
    r.root(d).find_list(list::LIST).unwrap().rows[i].clone()
}

fn select(r: &mut Rig, d: FormId, i: usize) {
    widgets::lists::select_row(r.root(d).find_list_mut(list::LIST).unwrap(), Some(i));
    r.event(d, AppEvent::Control(Event::Change(list::LIST.into())));
}

/// Connection › Beacon and New: the list and the dialog for a new beacon.
fn new_beacon(r: &mut Rig) -> (FormId, FormId) {
    r.menu(main_win::BEACON_ITEM);
    let l = r.form(list::FORM);
    r.click(l, list::NEW);
    (l, r.form(beacon::FORM))
}

/// An APRS position: the place as locator or coordinates, symbol and comment make the text; the
/// dialog finds them again in a beacon that repeats, also in one of another window.
#[test]
fn an_aprs_position_is_a_beacon() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.ports.states.insert(PortId(98), ready("Eins", "TEST98"));

    let (l, d) = new_beacon(&mut r);
    change(&mut r, d, beacon::MY_CALL, "DG1FAZ-1");
    assert_eq!(controls::combo_text(r.root(d), beacon::DESTINATION), "BEACON");
    r.click(d, beacon::APRS_MODE);
    assert_eq!(controls::combo_text(r.root(d), beacon::DESTINATION), "APRS WIDE2-1");
    let enabled = |r: &mut Rig, d, n: &str| r.root(d).find(n).unwrap().enabled;
    let preview = |r: &mut Rig, d| r.root(d).find(beacon::PREVIEW).unwrap().caption().to_string();
    assert!(!enabled(&mut r, d, beacon::SEND));
    assert!(preview(&mut r, d).starts_with("Locator"));
    shot(&mut r, d, "aprs-empty.png");
    change(&mut r, d, beacon::PLACE, "49.0583 8.2017");
    change(&mut r, d, beacon::COMMENT, "Grüße aus der Pfalz");
    assert_eq!(
        preview(&mut r, d),
        "49°03.50'N 8°12.10'E (JN49CB)\n!4903.50N/00812.10E-Gruesse aus der Pfalz"
    );
    let length = r.root(d).find(beacon::COMMENT_LENGTH).unwrap().caption().to_string();
    assert_eq!(length, "21 von 43 Zeichen");
    shot(&mut r, d, "aprs.png");
    change(&mut r, d, beacon::COMMENT, &"x".repeat(44));
    assert!(!enabled(&mut r, d, beacon::SEND));
    change(&mut r, d, beacon::COMMENT, "Grüße aus der Pfalz");
    // a symbol typed in
    change(&mut r, d, beacon::SYMBOL, "I&");
    ui::set_checked(r.root(d), beacon::REPEAT, true);
    r.click(d, beacon::SEND);
    let [Command::PutBeacon { id: 0, beacon: b }] = &sent(&r)[..] else { panic!("a new one") };
    let b = b.clone();
    assert_eq!(b.destination, "APRS WIDE2-1");
    assert_eq!(b.text, "!4903.50NI00812.10E&Gruesse aus der Pfalz");
    assert_eq!((b.minutes, b.restart), (10, false));
    r.press(l, list::CLOSE);

    // the one running again as it was typed in
    let edit = |r: &mut Rig, b: &BeaconSettings| {
        r.core(CoreEvent::Beacons { beacons: vec![info(4, b)] });
        r.menu(main_win::BEACON_ITEM);
        let l = r.form(list::FORM);
        r.click(l, list::EDIT);
        (l, r.form(beacon::FORM))
    };
    let (l, d) = edit(&mut r, &b);
    assert!(ui::checked(r.root(d), beacon::APRS_MODE));
    assert_eq!(ui::text(r.root(d), beacon::PLACE), "49.0583 8.2017");
    assert_eq!(ui::text(r.root(d), beacon::COMMENT), "Grüße aus der Pfalz");
    assert_eq!(controls::combo_text(r.root(d), beacon::SYMBOL), "I&");
    // the text has its own destination
    r.click(d, beacon::TEXT_MODE);
    assert_eq!(controls::combo_text(r.root(d), beacon::DESTINATION), "BEACON");
    r.click(d, beacon::APRS_MODE);
    assert_eq!(controls::combo_text(r.root(d), beacon::DESTINATION), "APRS WIDE2-1");
    // a symbol that is a percent sign, before a letter
    change(&mut r, d, beacon::SYMBOL, "/%");
    change(&mut r, d, beacon::COMMENT, "Turm %T");
    r.click(d, beacon::SEND);
    let percent = BeaconSettings { text: "!4903.50N/00812.10E%%Turm %T".into(), ..b.clone() };
    assert_eq!(sent(&r), [Command::PutBeacon { id: 4, beacon: percent.clone() }]);
    r.press(l, list::CLOSE);
    let (l, d) = edit(&mut r, &percent);
    assert_eq!(controls::combo_text(r.root(d), beacon::SYMBOL), "/%");
    assert_eq!(ui::text(r.root(d), beacon::COMMENT), "Turm %T");
    r.press(d, beacon::CANCEL);
    r.press(l, list::CLOSE);

    // one of another window
    let other = BeaconSettings { text: "!5006.12N/00840.50E>Unterwegs".into(), ..b };
    let (_, d) = edit(&mut r, &other);
    assert_eq!(ui::text(r.root(d), beacon::PLACE), "50°06.12'N 8°40.50'E");
    assert_eq!(controls::combo_text(r.root(d), beacon::SYMBOL), "/> Auto");
    assert_eq!(ui::text(r.root(d), beacon::COMMENT), "Unterwegs");
    r.click(d, beacon::SEND);
    assert_eq!(sent(&r), [Command::PutBeacon { id: 4, beacon: other }]);
}

/// The menu opens the list, also without a beacon, and New the dialog for one; while some repeat
/// the menu bar has their mark, also in a window that comes later.
#[test]
fn beacons_are_started_and_ended() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.app.model.ports.states.insert(PortId(98), ready("Eins", "TEST98"));
    r.app.model.ports.states.insert(PortId(99), ready("Zwei", "TEST99"));
    assert!(!mark(&mut r).visible);

    r.menu(main_win::BEACON_ITEM);
    let first = r.form(list::FORM);
    assert!(r.h.find(beacon::FORM).is_none());
    shot(&mut r, first, "beacons-empty.png");
    assert!(r.root(first).find_list(list::LIST).unwrap().rows.is_empty());
    let buttons = [list::NEW, list::EDIT, list::DELETE].map(|n| enabled_of(&mut r, first, n));
    assert_eq!(buttons, [true, false, false]);
    r.click(first, list::NEW);
    let d = r.form(beacon::FORM);
    let enabled = |r: &mut Rig, n: &str| r.root(d).find(n).unwrap().enabled;
    assert!(!enabled(&mut r, beacon::SEND));
    assert!(!enabled(&mut r, beacon::MINUTES) && !enabled(&mut r, beacon::RESTART));
    controls::set_selected(r.root(d), beacon::CHANNEL, Some(1));
    ui::set_text(r.root(d), beacon::MY_CALL, "DG1FAZ-1");
    ui::set_text(r.root(d), beacon::DESTINATION, "BEACON DB0ABC");
    ui::set_text(r.root(d), beacon::TEXT, "Grüße\r\naus JN49\r\n\r\n");
    ui::set_checked(r.root(d), beacon::REPEAT, true);
    r.event(d, AppEvent::Control(Event::Click(beacon::REPEAT.into())));
    assert!(enabled(&mut r, beacon::SEND) && enabled(&mut r, beacon::MINUTES));
    assert_eq!(r.root(d).find(beacon::LENGTH).unwrap().caption(), "14 von 256 Zeichen");
    // more than fits, or a wrong destination: nothing to send
    ui::set_text(r.root(d), beacon::TEXT, &"x".repeat(257));
    r.event(d, AppEvent::Control(Event::Change(beacon::TEXT.into())));
    assert!(!enabled(&mut r, beacon::SEND));
    ui::set_text(r.root(d), beacon::TEXT, "Grüße\r\naus JN49\r\n");
    ui::set_text(r.root(d), beacon::DESTINATION, "BEACON DB0ABC-77");
    r.event(d, AppEvent::Control(Event::Change(beacon::DESTINATION.into())));
    assert!(!enabled(&mut r, beacon::SEND));
    ui::set_text(r.root(d), beacon::DESTINATION, "beacon db0abc");
    change(&mut r, d, beacon::TEXT, "%(../x)");
    assert!(!enabled(&mut r, beacon::SEND), "no file of a beacon");
    ui::set_text(r.root(d), beacon::TEXT, "Grüße\r\naus JN49\r\n");
    r.event(d, AppEvent::Control(Event::Change(beacon::DESTINATION.into())));
    // every ten minutes at first, every minute at most
    assert_eq!(ui::text(r.root(d), beacon::MINUTES), "10");
    ui::set_text(r.root(d), beacon::MINUTES, "0");
    r.event(d, AppEvent::Control(Event::Exit(beacon::MINUTES.into())));
    assert_eq!(ui::text(r.root(d), beacon::MINUTES), "1");
    shot(&mut r, d, "beacon.png");
    sent(&r);
    r.click(d, beacon::SEND);
    assert!(r.h.find(beacon::FORM).is_none());
    let b = BeaconSettings {
        channel: "TEST99".into(),
        call: "DG1FAZ-1".into(),
        destination: "BEACON DB0ABC".into(),
        text: "Grüße\naus JN49".into(),
        minutes: 1,
        active: true,
        restart: false,
    };
    assert_eq!(sent(&r), [Command::PutBeacon { id: 0, beacon: b.clone() }]);

    // it has gone out, and is the one selected in the list
    r.core(CoreEvent::Beacons { beacons: vec![info(1, &b)] });
    let lv = r.root(first).find_list(list::LIST).unwrap();
    assert_eq!((lv.rows.len(), widgets::lists::selected_row(lv)), (1, Some(0)));
    assert!(enabled_of(&mut r, first, list::EDIT) && enabled_of(&mut r, first, list::DELETE));
    r.press(first, list::CLOSE);
    assert!(r.root(main).find_item(main_win::BEACON_ITEM).unwrap().checked);
    let m = mark(&mut r);
    assert!(m.visible && m.hint.starts_with("Bake an BEACON DB0ABC alle 1 min"), "{m:?}");
    assert_eq!(m.mark.unwrap().tone, widgets::status_mark::Tone::Good);
    shot(&mut r, main, "beacon-main.png");
    // (what is told for windows of before says nothing new)
    r.core(CoreEvent::Beacon { state: None });
    assert!(mark(&mut r).visible);
    let waits = BeaconInfo { waiting: true, ..info(1, &b) };
    r.core(CoreEvent::Beacons { beacons: vec![waits.clone()] });
    assert_eq!(mark(&mut r).mark.unwrap().tone, widgets::status_mark::Tone::Bad);

    // a click on the mark opens the list
    let off = BeaconSettings { active: false, channel: "*".into(), ..b.clone() };
    let missing = BeaconInfo { missing: Some("wx.txt".into()), ..info(3, &b) };
    r.core(CoreEvent::Beacons { beacons: vec![waits, info(2, &off), missing] });
    assert!(mark(&mut r).hint.starts_with("2 Baken"), "{:?}", mark(&mut r).hint);
    r.click(main, main_win::BEACON_MARK);
    let l = r.form(list::FORM);
    shot(&mut r, l, "beacons.png");
    let cells = |r: &mut Rig, i| row(r, l, i).cells;
    assert_eq!(cells(&mut r, 0)[..4], ["DG1FAZ-1", "Zwei", "BEACON DB0ABC", "1"]);
    assert_eq!(cells(&mut r, 0)[5..], ["wartet auf Kanal", "Grüße aus JN49"]);
    assert_eq!((&cells(&mut r, 1)[1][..], &cells(&mut r, 1)[5][..]), ("Alle Kanäle", "aus"));
    assert_eq!(cells(&mut r, 2)[5], "wx.txt fehlt");
    let on: Vec<bool> = (0..3).map(|i| row(&mut r, l, i).check.is_checked()).collect();
    assert_eq!(on, [true, false, true]);
    // a box switches one on or off
    r.root(l).find_list_mut(list::LIST).unwrap().rows[1].check = widgets::lists::RowCheck::Checked;
    r.event(l, AppEvent::Control(Event::Change(list::LIST.into())));
    let on = BeaconSettings { active: true, ..off.clone() };
    assert_eq!(sent(&r), [Command::PutBeacon { id: 2, beacon: on.clone() }]);
    // one is changed: it repeats, and one that is off stays off
    r.core(CoreEvent::Beacons { beacons: vec![info(1, &b), info(2, &off), info(3, &b)] });
    select(&mut r, l, 1);
    assert_eq!(sent(&r), []);
    r.event(l, AppEvent::Control(Event::DoubleClick(widgets::input::Source::named(list::LIST))));
    let d = r.form(beacon::FORM);
    shot(&mut r, d, "beacon-edit.png");
    assert_eq!(ui::text(r.root(d), beacon::TEXT).replace("\r\n", "\n"), b.text);
    assert_eq!(controls::selected(r.root(d), beacon::CHANNEL), Some(2));
    assert!(ui::checked(r.root(d), beacon::REPEAT) && !enabled_of(&mut r, d, beacon::REPEAT));
    ui::set_checked(r.root(d), beacon::RESTART, true);
    r.click(d, beacon::SEND);
    let changed = BeaconSettings { restart: true, ..off };
    assert_eq!(sent(&r), [Command::PutBeacon { id: 2, beacon: changed }]);
    // the list follows, the last one selected when the one is gone
    select(&mut r, l, 2);
    r.click(l, list::DELETE);
    assert_eq!(sent(&r), [Command::DeleteBeacon { id: 3 }]);
    r.core(CoreEvent::Beacons { beacons: vec![info(1, &b), info(2, &on)] });
    let lv = r.root(l).find_list(list::LIST).unwrap();
    assert_eq!((lv.rows.len(), widgets::lists::selected_row(lv)), (2, Some(1)));
    r.core(CoreEvent::Beacons { beacons: vec![] });
    assert!(!mark(&mut r).visible);
    assert!(!r.root(main).find_item(main_win::BEACON_ITEM).unwrap().checked);
    assert!(!enabled_of(&mut r, l, list::EDIT) && enabled_of(&mut r, l, list::NEW));
    r.press(l, list::CLOSE);

    // the last one is offered again; once
    let (l, d) = new_beacon(&mut r);
    ui::set_checked(r.root(d), beacon::REPEAT, false);
    r.event(d, AppEvent::Control(Event::Click(beacon::REPEAT.into())));
    r.click(d, beacon::SEND);
    assert_eq!(sent(&r), [Command::SendBeacon { beacon: b }]);
    assert_eq!(r.app.config.run.history.beacon.minutes, 1);
    r.press(l, list::CLOSE);

    // an older core sends none
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::BEACON_ITEM);
    assert!(r.h.find(list::FORM).is_none());
}

fn enabled_of(r: &mut Rig, d: FormId, n: &str) -> bool {
    r.root(d).find(n).unwrap().enabled
}

/// PaxNet's callsign is offered while it runs: a beacon under it is one of PaxNet, on its
/// channels. While it is switched off, its beacons rest and the mark does not count them.
#[test]
fn a_beacon_of_paxnet() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.ports.states.insert(PortId(98), ready("Eins", "TEST98"));
    r.app.model.ports.states.insert(PortId(99), ready("Zwei", "TEST99"));
    let ports_off = vec!["TEST98".to_string()];
    let node = NodeSettings { call: "DB0NOD".into(), ports_off, ..NodeSettings::default() };
    r.app.config.devices.push(config::Device::new(DeviceKind::Node(node)));
    r.app.config.my_calls = vec![config::MyCall { call: "DG1FAZ".into(), ..Default::default() }];
    let (l, d) = new_beacon(&mut r);
    let channels = |r: &mut Rig| controls::items(r.root(d), beacon::CHANNEL);
    assert_eq!(channels(&mut r), ["Eins", "Zwei", "Alle Kanäle"]);
    let calls = controls::items(r.root(d), beacon::MY_CALL);
    assert_eq!(calls.last().map(String::as_str), Some("DB0NOD"));
    change(&mut r, d, beacon::MY_CALL, "db0nod");
    assert_eq!(channels(&mut r), ["Zwei", "Alle Kanäle"]);
    change(&mut r, d, beacon::TEXT, "Digi");
    ui::set_checked(r.root(d), beacon::REPEAT, true);
    r.click(d, beacon::SEND);
    let [Command::PutBeacon { id: 0, beacon: b }] = &sent(&r)[..] else { panic!("a new one") };
    let b = b.clone();
    assert_eq!((&b.call[..], &b.channel[..]), ("", "TEST99"));
    r.press(l, list::CLOSE);

    r.core(CoreEvent::Beacons { beacons: vec![info(1, &b)] });
    assert!(mark(&mut r).visible);
    r.menu(main_win::BEACON_ITEM);
    let l = r.form(list::FORM);
    assert_eq!(row(&mut r, l, 0).cells[0], "DB0NOD");
    r.press(l, list::CLOSE);
    r.app.config.devices.last_mut().unwrap().disabled = true;
    r.core(CoreEvent::Beacons { beacons: vec![BeaconInfo { waiting: true, ..info(1, &b) }] });
    assert!(!mark(&mut r).visible);
    r.menu(main_win::BEACON_ITEM);
    let l = r.form(list::FORM);
    let cells = row(&mut r, l, 0).cells;
    assert_eq!((&cells[0][..], &cells[5][..]), ("PaxNet", "PaxNet ist aus"));
}

/// A channel lent to another Paxon takes no beacon, neither of the program nor of PaxNet; one
/// that is on it stays there when it is changed.
#[test]
fn no_beacon_on_a_lent_channel() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = |port: &str| {
        let t = config::TncSettings { port: port.into(), ..Default::default() };
        config::Device::new(DeviceKind::Kiss(t))
    };
    let node = NodeSettings { call: "DB0NOD".into(), ..NodeSettings::default() };
    config.devices = vec![tnc("COM98"), tnc("COM99"), config::Device::new(DeviceKind::Node(node))];
    config.devices[0].lent = true;
    config.my_calls = vec![config::MyCall { call: "DG1FAZ".into(), ..Default::default() }];
    let mut r = Rig::with(&fonts, config, None);
    r.app.model.ports.states.insert(PortId(0), ready("KISS COM98", "TEST98"));
    r.app.model.ports.states.insert(PortId(1), ready("KISS COM99", "TEST99"));
    let (l, d) = new_beacon(&mut r);
    let channels = |r: &mut Rig, d| controls::items(r.root(d), beacon::CHANNEL);
    assert_eq!(channels(&mut r, d), ["KISS COM99", "Alle Kanäle"]);
    change(&mut r, d, beacon::MY_CALL, "db0nod");
    assert_eq!(channels(&mut r, d), ["KISS COM99", "Alle Kanäle"]);
    r.press(d, beacon::CANCEL);

    let b = BeaconSettings {
        channel: "TEST98".into(),
        call: "DG1FAZ".into(),
        destination: "BEACON".into(),
        text: "Hallo".into(),
        minutes: 10,
        active: true,
        restart: false,
    };
    r.core(CoreEvent::Beacons { beacons: vec![info(1, &b)] });
    assert_eq!(row(&mut r, l, 0).cells[1], "KISS COM98");
    select(&mut r, l, 0);
    r.click(l, list::EDIT);
    let d = r.form(beacon::FORM);
    assert_eq!(channels(&mut r, d), ["KISS COM98", "KISS COM99", "Alle Kanäle"]);
    assert_eq!(controls::selected(r.root(d), beacon::CHANNEL), Some(0));
}

/// A core that knows one beacon: the list has that one, text and channel are as it takes them.
#[test]
fn a_core_with_one_beacon() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core.one_beacon.store(true, std::sync::atomic::Ordering::SeqCst);
    r.app.model.ports.states.insert(PortId(98), ready("Eins", "TEST98"));
    let (l, d) = new_beacon(&mut r);
    assert_eq!(controls::items(r.root(d), beacon::CHANNEL), ["Eins"]);
    change(&mut r, d, beacon::MY_CALL, "DG1FAZ");
    change(&mut r, d, beacon::TEXT, "%(../x) %T");
    ui::set_checked(r.root(d), beacon::REPEAT, true);
    r.event(d, AppEvent::Control(Event::Click(beacon::REPEAT.into())));
    assert!(!enabled_of(&mut r, d, beacon::RESTART));
    r.click(d, beacon::SEND);
    let b = paxcore::Beacon {
        radio: "TEST98".into(),
        my_call: "DG1FAZ".into(),
        destination: "BEACON".into(),
        text: "%(../x) %T".into(),
        minutes: 10,
    };
    assert_eq!(sent(&r), [Command::Beacon { beacon: Some(b.clone()) }]);
    let state = paxcore::BeaconState { beacon: b, next: 600, waiting: false, sent: 1 };
    r.core(CoreEvent::Beacon { state: Some(state) });
    assert!(mark(&mut r).visible);
    r.click(l, list::DELETE);
    assert_eq!(sent(&r), [Command::Beacon { beacon: None }]);
    r.core(CoreEvent::Beacon { state: None });
    assert!(!mark(&mut r).visible);
}

/// Another window deletes the first beacon: the one selected stays it, Delete deletes that one.
#[test]
fn the_beacon_selected_stays_selected() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let b = |text: &str| BeaconSettings { text: text.into(), ..Default::default() };
    let all = [info(1, &b("a")), info(2, &b("b")), info(3, &b("c"))];
    r.core(CoreEvent::Beacons { beacons: all.to_vec() });
    r.menu(main_win::BEACON_ITEM);
    let l = r.form(list::FORM);
    select(&mut r, l, 1);
    sent(&r);
    r.core(CoreEvent::Beacons { beacons: all[1..].to_vec() });
    r.click(l, list::DELETE);
    assert_eq!(sent(&r), [Command::DeleteBeacon { id: 2 }]);
    // the one selected is gone: the next one has its place
    r.core(CoreEvent::Beacons { beacons: all[2..].to_vec() });
    let lv = r.root(l).find_list(list::LIST).unwrap();
    assert_eq!(widgets::lists::selected_row(lv), Some(0));
}
