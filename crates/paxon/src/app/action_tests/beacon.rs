//! Connection › Beacon.

use super::*;
use crate::controls;
use crate::forms::beacon::id as beacon;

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

/// The dialog starts the beacon in the core and ends it; while it repeats, the menu bar has
/// its mark and the menu item is checked, also in a window that comes later.
#[test]
fn a_beacon_is_started_and_ended() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let state = |name: &str, id: &str| crate::app::PortState {
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        }),
    };
    r.app.model.ports.states.insert(PortId(98), state("Eins", "TEST98"));
    r.app.model.ports.states.insert(PortId(99), state("Zwei", "TEST99"));
    let beacons = |r: &Rig| {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::Beacon { beacon } => Some(beacon),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert!(!mark(&mut r).visible);

    r.menu(main_win::BEACON_ITEM);
    let d = r.form(beacon::FORM);
    let enabled = |r: &mut Rig, n: &str| r.root(d).find(n).unwrap().enabled;
    assert!(!enabled(&mut r, beacon::SEND) && !enabled(&mut r, beacon::END));
    assert!(!enabled(&mut r, beacon::MINUTES));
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
    r.event(d, AppEvent::Control(Event::Change(beacon::DESTINATION.into())));
    // every ten minutes at first, every minute at most
    assert_eq!(ui::text(r.root(d), beacon::MINUTES), "10");
    ui::set_text(r.root(d), beacon::MINUTES, "0");
    r.event(d, AppEvent::Control(Event::Exit(beacon::MINUTES.into())));
    assert_eq!(ui::text(r.root(d), beacon::MINUTES), "1");
    beacons(&r);
    r.click(d, beacon::SEND);
    assert!(r.h.find(beacon::FORM).is_none());
    let b = paxcore::Beacon {
        radio: "TEST99".into(),
        my_call: "DG1FAZ-1".into(),
        destination: "BEACON DB0ABC".into(),
        text: "Grüße\naus JN49".into(),
        minutes: 1,
    };
    assert_eq!(beacons(&r), [Some(b.clone())]);

    // it has gone out
    let state = |waiting| paxcore::BeaconState { beacon: b.clone(), next: 600, waiting, sent: 1 };
    r.core(CoreEvent::Beacon { state: Some(state(false)) });
    assert!(r.root(main).find_item(main_win::BEACON_ITEM).unwrap().checked);
    let m = mark(&mut r);
    assert!(m.visible && m.hint.starts_with("Bake an BEACON DB0ABC alle 1 min"), "{m:?}");
    assert_eq!(m.mark.unwrap().tone, widgets::status_mark::Tone::Good);
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(main).render(&fonts).save_png(Path::new(&dir).join("beacon-main.png")).unwrap();
    }
    r.core(CoreEvent::Beacon { state: Some(state(true)) });
    assert_eq!(mark(&mut r).mark.unwrap().tone, widgets::status_mark::Tone::Bad);

    // a click on the mark opens the dialog with it; End ends it
    r.click(main, main_win::BEACON_MARK);
    let d = r.form(beacon::FORM);
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(d).render(&fonts).save_png(Path::new(&dir).join("beacon.png")).unwrap();
    }
    assert_eq!(ui::text(r.root(d), beacon::TEXT).replace("\r\n", "\n"), b.text);
    assert_eq!(controls::selected(r.root(d), beacon::CHANNEL), Some(1));
    assert!(ui::checked(r.root(d), beacon::REPEAT));
    let text = r.root(d).find(beacon::STATE).unwrap().caption().to_string();
    assert!(text.contains("wartet"), "{text}");
    r.click(d, beacon::END);
    assert_eq!(beacons(&r), [None]);
    r.core(CoreEvent::Beacon { state: None });
    assert!(!mark(&mut r).visible);
    assert!(!r.root(main).find_item(main_win::BEACON_ITEM).unwrap().checked);

    // the last one is offered again; once: no minutes
    r.menu(main_win::BEACON_ITEM);
    let d = r.form(beacon::FORM);
    ui::set_checked(r.root(d), beacon::REPEAT, false);
    r.event(d, AppEvent::Control(Event::Click(beacon::REPEAT.into())));
    r.click(d, beacon::SEND);
    assert_eq!(beacons(&r), [Some(paxcore::Beacon { minutes: 0, ..b })]);
    assert_eq!(r.app.config.run.history.beacon.minutes, 1);

    // an older core sends none
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::BEACON_ITEM);
    assert!(r.h.find(beacon::FORM).is_none());
}
