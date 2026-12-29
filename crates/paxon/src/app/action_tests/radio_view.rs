use super::*;

use crate::forms::radio_memory::id as memory;
use crate::forms::radio_view::id as radio;
use config::{RadioMemory, RadioSetting};
use paxcore::{ConnectError, PortRadio, RadioState, RequestId};
use widgets::lists;

const PORT: PortId = PortId(1);
const DB0ABC: RadioSetting =
    RadioSetting { frequency: 438_300_000, shift: -7_600_000, mode: 2, power: 2 };
const DB0XYZ: RadioSetting = RadioSetting { frequency: 144_875_000, shift: 0, mode: 2, power: 2 };

fn memory_of(name: &str, radio: RadioSetting, station: &str) -> RadioMemory {
    RadioMemory { name: name.into(), radio, station: station.into() }
}

/// A KISS TNC and a UV-K5 on DB0ABC, two memories; the second has no power of its own.
fn config_with_radio() -> config::Config {
    let mut kind = config::DeviceKind::Pr430(config::Pr430Settings {
        port: "COM5".into(),
        ..Default::default()
    });
    kind.set_radio(&DB0ABC);
    let kiss = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config::Config {
        my_calls: vec![config::MyCall { call: "DL1ABC".into(), ..Default::default() }],
        devices: vec![
            config::Device::new(config::DeviceKind::Kiss(kiss)),
            config::Device::new(kind),
        ],
        radio_memories: vec![
            memory_of("Berg", DB0ABC, ""),
            memory_of("Tal", RadioSetting { power: 0, ..DB0XYZ }, "DB0XYZ-8"),
        ],
        ..Default::default()
    }
}

fn ready(r: &mut Rig) {
    r.core(CoreEvent::PortStatus {
        port: PORT,
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: "PR430 COM5".into(),
            id: "PR430COM5".into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    });
}

/// The transceiver on what is set.
fn settled(setting: RadioSetting) -> PortRadio {
    let state = RadioState {
        wanted: setting,
        here: true,
        reported: setting,
        settled: true,
        s_meter: 30,
        dcd: true,
        ..Default::default()
    };
    PortRadio { setting, state: Some(state), ..Default::default() }
}

/// What was sent for the transceiver since the last time: the last question, the settings.
fn sent(r: &Rig) -> (Option<RequestId>, Vec<RadioSetting>, Vec<Command>) {
    let (mut asked, mut set, mut other) = (None, Vec::new(), Vec::new());
    for c in r.core.take_sent() {
        match c {
            Command::RadioState { request, port: PORT } => asked = Some(request),
            Command::SetRadio { port: PORT, radio, disconnect: true } => set.push(radio),
            Command::Connect { .. } | Command::SetRadio { .. } => other.push(c),
            _ => {}
        }
    }
    (asked, set, other)
}

fn told(r: &mut Rig, request: Option<RequestId>, radio: PortRadio) {
    let request = request.expect("asked");
    r.core(CoreEvent::RadioState { request, port: PORT, radio: Some(radio) });
}

/// The program with the window open and the transceiver told as on DB0ABC.
fn opened(fonts: &Fonts) -> (Rig<'_>, FormId) {
    let mut r = Rig::with(fonts, config_with_radio(), None);
    ready(&mut r);
    r.core.take_sent();
    r.menu(main_win::RADIO_VIEW_ITEM);
    let w = r.form(radio::FORM);
    let asked = sent(&r).0;
    told(&mut r, asked, settled(DB0ABC));
    (r, w)
}

fn select(r: &mut Rig, w: FormId, row: usize) {
    lists::select_row(r.root(w).find_list_mut(radio::MEMORIES).unwrap(), Some(row));
    r.event(w, AppEvent::Control(Event::Change(radio::MEMORIES.into())));
}

fn enabled(r: &mut Rig, w: FormId, name: &str) -> bool {
    r.root(w).find(name).unwrap().enabled
}

fn key(r: &mut Rig, w: FormId, key: Key, mods: Mods) {
    r.event(w, AppEvent::KeyDown(key, mods));
}

/// The window shows how the transceiver stands and asks for it again, and tunes it.
#[test]
fn the_window_of_a_transceiver() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    assert_eq!(r.action(main_win::RADIO_VIEW, "Checked"), Some(true));
    assert!(!r.h.is_modal(w));
    assert_eq!(crate::controls::items(r.root(w), radio::DEVICE).len(), 1);
    assert_eq!(caption(r.root(w), radio::SHOWN_FREQUENCY), "438.3000 MHz");
    assert_eq!(caption(r.root(w), radio::SHOWN_SHIFT), "-7.6 MHz");
    assert_eq!(caption(r.root(w), radio::SHOWN_MODE), "AFSK 1200");
    assert_eq!(caption(r.root(w), radio::SHOWN_POWER), "mittel");
    assert_eq!(caption(r.root(w), radio::STATE), "");
    assert_eq!(ui::text(r.root(w), radio::FREQUENCY), "438.300");
    // nothing more before the next question is due
    assert!(sent(&r).0.is_none());

    // the arrows in the frequency
    r.h.set_focus(w, radio::FREQUENCY);
    key(&mut r, w, Key::Up, Mods::default());
    let (asked, set, _) = sent(&r);
    assert_eq!(set, [RadioSetting { frequency: 438_312_500, ..DB0ABC }]);
    assert_eq!(caption(r.root(w), radio::SHOWN_FREQUENCY), "438.3125 MHz");
    assert_eq!(caption(r.root(w), radio::STATE), "Wird eingestellt");
    // the next one goes on from there, and only the last question counts
    key(&mut r, w, Key::Left, Mods::default());
    let (again, set, _) = sent(&r);
    let wish = RadioSetting { frequency: 437_312_500, ..DB0ABC };
    assert_eq!(set, [wish]);
    told(&mut r, asked, settled(DB0ABC));
    assert_eq!(caption(r.root(w), radio::SHOWN_FREQUENCY), "437.3125 MHz");
    told(&mut r, again, settled(wish));
    assert_eq!(caption(r.root(w), radio::STATE), "");

    // typed: the answers leave it alone, Enter tunes; what is no frequency beeps
    crate::controls::set_text(r.root(w), radio::FREQUENCY, "433");
    r.event(w, AppEvent::Control(Event::Change(radio::FREQUENCY.into())));
    key(&mut r, w, Key::Left, Mods::default());
    assert!(sent(&r).1.is_empty());
    r.app.ask_radio();
    let asked = sent(&r).0;
    told(&mut r, asked, settled(wish));
    assert_eq!(ui::text(r.root(w), radio::FREQUENCY), "433");
    key(&mut r, w, Key::Enter, Mods::default());
    assert_eq!(sent(&r).1, [RadioSetting { frequency: 433_000_000, ..DB0ABC }]);
    crate::controls::set_text(r.root(w), radio::FREQUENCY, "100");
    r.event(w, AppEvent::Control(Event::Change(radio::FREQUENCY.into())));
    key(&mut r, w, Key::Enter, Mods::default());
    assert!(sent(&r).1.is_empty());
    assert_eq!(r.calls.borrow().beeps, 1);
    key(&mut r, w, Key::Escape, Mods::default());
    assert_eq!(ui::text(r.root(w), radio::FREQUENCY), "433.000");

    // another mode
    crate::controls::set_selected(r.root(w), radio::MODE, Some(0));
    r.event(w, AppEvent::Control(Event::Change(radio::MODE.into())));
    let radio = RadioSetting { frequency: 433_000_000, mode: 1, ..DB0ABC };
    let (asked, set, _) = sent(&r);
    assert_eq!(set, [radio]);
    // ... which it does not take: what it is on
    let mut state = settled(radio);
    if let Some(s) = &mut state.state {
        (s.settled, s.refused, s.reported.mode) = (false, true, 2);
    }
    told(&mut r, asked, state);
    assert_eq!(caption(r.root(w), radio::SHOWN_MODE), "AFSK 1200");
    assert_eq!(caption(r.root(w), radio::STATE), "Das Gerät nimmt die Einstellung nicht an");

    r.menu(main_win::RADIO_VIEW_ITEM);
    assert!(r.h.find(radio::FORM).is_none() && r.app.ui.radio_view.is_none());
    assert_eq!(r.action(main_win::RADIO_VIEW, "Checked"), Some(false));
}

/// Without a transceiver, with one switched off and with an older core there is no window.
#[test]
fn the_window_needs_a_transceiver() {
    let fonts = crate::resources::fonts();
    let offered = |r: &mut Rig| {
        let main = r.main;
        r.event(main, AppEvent::Wake);
        let item = r.root(main).find_item(main_win::RADIO_VIEW_ITEM).unwrap();
        assert!(item.visible, "grey, not gone");
        item.enabled
    };
    let mut r = Rig::new(&fonts);
    ready(&mut r);
    assert!(!offered(&mut r));
    r.menu(main_win::RADIO_VIEW_ITEM);
    assert!(r.h.find(radio::FORM).is_none());
    let (mut r, _) = opened(&fonts);
    ready(&mut r);
    assert!(offered(&mut r));
    r.app.config.devices[1].disabled = true;
    r.core(CoreEvent::Beacon { state: None });
    assert!(r.h.find(radio::FORM).is_none());
    assert!(!offered(&mut r));
}

/// A transceiver that does not answer cannot be tuned; its memories can be changed.
#[test]
fn a_transceiver_that_does_not_answer() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::with(&fonts, config_with_radio(), None);
    ready(&mut r);
    r.menu(main_win::RADIO_VIEW_ITEM);
    let w = r.form(radio::FORM);
    let asked = sent(&r).0;
    let mut radio = settled(DB0ABC);
    radio.state = Some(RadioState { here: false, ..radio.state.unwrap() });
    told(&mut r, asked, radio);
    assert_eq!(caption(r.root(w), radio::STATE), "Keine Antwort vom Gerät");
    for name in [radio::FREQUENCY, radio::SHIFT, radio::MODE, radio::SET, radio::CONNECT] {
        assert!(!enabled(&mut r, w, name), "{name}");
    }
    assert!(enabled(&mut r, w, radio::EDIT) && enabled(&mut r, w, radio::STORE));
    r.event(w, AppEvent::Control(Event::DoubleClick(radio::MEMORIES.into())));
    assert!(sent(&r).1.is_empty());
}

/// Links on the channel end only after a question; the power alone ends none.
#[test]
fn links_end_after_a_question() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    let linked = |links: &[&str]| PortRadio {
        links: links.iter().map(|l| l.to_string()).collect(),
        ..settled(DB0ABC)
    };
    select(&mut r, w, 1);
    r.app.ask_radio();
    let asked = sent(&r).0;
    told(&mut r, asked, linked(&["DB0ABC", "DB0NET"]));
    r.press(w, radio::SET);
    let q = r.form(msg_box::FORM);
    let text = r.root(q).find(msg_box::MESSAGE).unwrap().caption().replace(['\r', '\n'], " ");
    assert!(text.contains("2 Verbindungen auf diesem Funkkanal"), "{text}");
    assert!(sent(&r).1.is_empty());
    r.close(q, DialogResult::No);
    assert!(sent(&r).1.is_empty());
    r.press(w, radio::SET);
    let q = r.form(msg_box::FORM);
    r.close(q, DialogResult::Yes);
    // (the power the memory leaves unchanged stays)
    let (asked, set, _) = sent(&r);
    assert_eq!(set, [DB0XYZ]);
    told(&mut r, asked, PortRadio { setting: DB0ABC, ending: true, ..linked(&["DB0ABC"]) });
    assert_eq!(caption(r.root(w), radio::STATE), "Verbindungen werden getrennt");

    let (mut r, w) = opened(&fonts);
    r.app.ask_radio();
    let asked = sent(&r).0;
    told(&mut r, asked, linked(&["DB0ABC"]));
    crate::controls::set_selected(r.root(w), radio::POWER, Some(2));
    r.event(w, AppEvent::Control(Event::Change(radio::POWER.into())));
    assert!(r.h.find(msg_box::FORM).is_none());
    assert_eq!(sent(&r).1, [RadioSetting { power: 3, ..DB0ABC }]);
}

/// Connect tunes first and connects only once the transceiver is there.
#[test]
fn connect_waits_for_the_transceiver() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    // the first memory has no station
    assert!(enabled(&mut r, w, radio::SET) && !enabled(&mut r, w, radio::CONNECT));
    select(&mut r, w, 1);
    r.press(w, radio::CONNECT);
    let (asked, set, other) = sent(&r);
    assert_eq!((set, other), (vec![DB0XYZ], vec![]));
    assert_eq!(caption(r.root(w), radio::STATE), "Verbinden mit DB0XYZ-8");
    // not yet: it still says how it stands where it was
    let before = PortRadio { setting: DB0XYZ, ..settled(DB0ABC) };
    told(&mut r, asked, before);
    r.app.ask_radio();
    let (asked, _, other) = sent(&r);
    assert!(other.is_empty(), "{other:?}");
    told(&mut r, asked, settled(DB0XYZ));
    let (_, _, other) = sent(&r);
    let [Command::Connect { request, channel, port: PORT, my_call, path, .. }] = &other[..] else {
        panic!("{other:?}");
    };
    assert_eq!((&my_call[..], &path[..], *channel), ("DL1ABC", "DB0XYZ-8", Some(CH1)));
    r.core(CoreEvent::ConnectResult { request: *request, channel: Some(CH1), result: Ok(()) });
    assert_eq!(r.app.config.run.history.stations[0].call, "DB0XYZ-8");
    assert!(r.h.find(msg_box::FORM).is_none());

    // it does not take the frequency: nothing is sent, the window says so
    select(&mut r, w, 1);
    r.press(w, radio::CONNECT);
    let asked = sent(&r).0;
    let mut state = settled(DB0XYZ);
    if let Some(s) = &mut state.state {
        (s.settled, s.refused) = (false, true);
    }
    told(&mut r, asked, state);
    assert!(sent(&r).2.is_empty());
    let q = r.form(msg_box::FORM);
    let text = r.root(q).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.starts_with("DB0XYZ-8: "), "{text}");
    r.close(q, DialogResult::Ok);

    // a connect that fails
    r.press(w, radio::CONNECT);
    let asked = sent(&r).0;
    told(&mut r, asked, settled(DB0XYZ));
    let other = sent(&r).2;
    let [Command::Connect { request, .. }] = &other[..] else { panic!("{other:?}") };
    let result = Err(ConnectError::NoFreeChannel);
    r.core(CoreEvent::ConnectResult { request: *request, channel: None, result });
    r.form(msg_box::FORM);
}

/// Memories entered, changed, moved and deleted; they are settings of the core.
#[test]
fn memories_are_kept() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    let names = |r: &Rig| {
        r.app.config.radio_memories.iter().map(|m| m.name.clone()).collect::<Vec<_>>().join(" ")
    };
    // a new one with what is set
    r.press(w, radio::STORE);
    let d = r.form(memory::FORM);
    assert_eq!(ui::text(r.root(d), memory::FREQUENCY), "438.300");
    assert!(enabled(&mut r, d, memory::OK));
    let enter = |r: &mut Rig, name: &str, text: &str| {
        crate::controls::set_text(r.root(d), name, text);
        r.event(d, AppEvent::Control(Event::Change(name.into())));
    };
    enter(&mut r, memory::STATION, "db0abc-99");
    assert!(!enabled(&mut r, d, memory::OK));
    enter(&mut r, memory::STATION, "db0net db0abc");
    enter(&mut r, memory::FREQUENCY, "");
    assert!(!enabled(&mut r, d, memory::OK));
    enter(&mut r, memory::FREQUENCY, "433,65");
    assert!(enabled(&mut r, d, memory::OK));
    r.press(d, memory::OK);
    assert!(r.h.find(memory::FORM).is_none());
    // (without a name it has that of its station)
    let radio = RadioSetting { frequency: 433_650_000, ..DB0ABC };
    let new = memory_of("DB0NET DB0ABC", radio, "DB0NET DB0ABC");
    assert_eq!(r.app.config.radio_memories[2], new);
    let row = |r: &mut Rig| {
        let l = r.root(w).find_list(radio::MEMORIES).unwrap();
        lists::selected_row(l).map(|i| l.rows[i].cells.join("|"))
    };
    let cells = "DB0NET DB0ABC|433.6500|-7.6|AFSK 1200|DB0NET DB0ABC";
    assert_eq!(row(&mut r).as_deref(), Some(cells));

    // changed
    select(&mut r, w, 0);
    r.press(w, radio::EDIT);
    let d = r.form(memory::FORM);
    crate::controls::set_text(r.root(d), memory::NAME, "Turm");
    r.press(d, memory::OK);
    assert_eq!(names(&r), "Turm Tal DB0NET DB0ABC");

    // moved, by the keys and the menu
    r.h.set_focus(w, radio::MEMORIES);
    let alt = Mods { alt: true, ..Mods::default() };
    key(&mut r, w, Key::Down, alt);
    assert_eq!(names(&r), "Tal Turm DB0NET DB0ABC");
    r.event(w, AppEvent::Control(Event::ContextPopup(radio::MEMORIES.into())));
    r.click(w, "move_up");
    assert_eq!(names(&r), "Turm Tal DB0NET DB0ABC");
    key(&mut r, w, Key::Up, alt);
    assert_eq!(names(&r), "Turm Tal DB0NET DB0ABC");

    // by their numbers
    sent(&r);
    key(&mut r, w, Key::Char('2'), alt);
    assert_eq!(sent(&r).1, [DB0XYZ]);

    // deleted after a question
    r.press(w, radio::DELETE);
    let q = r.form(msg_box::FORM);
    r.close(q, DialogResult::Yes);
    assert_eq!(names(&r), "Turm DB0NET DB0ABC");
}

/// The window stays above the others if wanted, also the next time.
#[test]
fn the_window_stays_on_top() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    let on_top = |r: &mut Rig, w| r.root(w).window().unwrap().stay_on_top;
    assert!(!on_top(&mut r, w));
    crate::controls::set_checked(r.root(w), radio::ON_TOP, true);
    r.click(w, radio::ON_TOP);
    assert!(on_top(&mut r, w));
    r.menu(main_win::RADIO_VIEW_ITEM);
    r.menu(main_win::RADIO_VIEW_ITEM);
    let w = r.form(radio::FORM);
    assert!(on_top(&mut r, w));
    assert_eq!(crate::controls::checked(r.root(w), radio::ON_TOP), Some(true));
}

/// Another window deletes the first memory while the second is changed here: it stays the one
/// that is changed.
#[test]
fn a_memory_moved_by_another_window_is_still_the_one_changed() {
    let fonts = crate::resources::fonts();
    let (mut r, w) = opened(&fonts);
    let names = |r: &Rig| {
        r.app.config.radio_memories.iter().map(|m| m.name.clone()).collect::<Vec<_>>().join(" ")
    };
    r.app.config.radio_memories.push(memory_of("Turm", DB0ABC, ""));
    r.app.config.radio_memories.push(memory_of("Wald", DB0ABC, ""));
    select(&mut r, w, 1);
    r.press(w, radio::EDIT);
    let d = r.form(memory::FORM);
    r.app.config.radio_memories.remove(0);
    crate::controls::set_text(r.root(d), memory::NAME, "Tal 2");
    r.press(d, memory::OK);
    assert_eq!(names(&r), "Tal 2 Turm Wald");
    // deleted there: it is entered as a new one
    select(&mut r, w, 0);
    r.press(w, radio::EDIT);
    let d = r.form(memory::FORM);
    r.app.config.radio_memories.remove(0);
    r.press(d, memory::OK);
    assert_eq!(names(&r), "Turm Wald Tal 2");
}
