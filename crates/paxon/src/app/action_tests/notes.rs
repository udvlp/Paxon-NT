//! The notifications of the system while the program is not in front.

use portable::time::{Duration, Instant};

use config::SoundEvent;
use paxcore::{Console, DisconnectReason, OutputKind};

use super::*;

fn received(channel: usize, text: &str) -> CoreEvent {
    let channel = Console::new(channel).unwrap();
    CoreEvent::Output { channel, kind: OutputKind::Received, text: text.into() }
}

fn connected(channel: usize) -> CoreEvent {
    CoreEvent::Connected { channel: ChannelNo::new(channel).unwrap(), outgoing: false }
}

/// The notifications shown since the last call: title, text, channel.
fn shown(r: &Rig) -> Vec<(String, String, usize)> {
    let notes = std::mem::take(&mut r.calls.borrow_mut().notes);
    notes.into_iter().map(|n| (n.title, n.text, n.channel)).collect()
}

#[test]
fn a_station_calling_is_told_while_the_program_is_not_in_front() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let text = crate::sound_scheme::event_name(SoundEvent::ConnectedIn).to_string();
    // in front: the user sees it
    r.connect(2, "DL1ABC");
    r.core(connected(2));
    assert_eq!(shown(&r), []);

    r.h.set_active(false);
    // the call may come after the event
    r.core.push(connected(3));
    r.connect(3, "DL2XYZ-7");
    assert_eq!(shown(&r), [("DL2XYZ-7".into(), text, 3)]);
    // an event without a notification
    let no = ChannelNo::new(3).unwrap();
    r.core(CoreEvent::Disconnected { channel: no, reason: DisconnectReason::Normal });
    assert_eq!(shown(&r), []);
    // the hook's
    r.core(CoreEvent::Sound { event: SoundEvent::Ring, call: Some("DL1ABC".into()) });
    let ring = shown(&r);
    assert_eq!((ring.len(), ring[0].2), (1, 2));

    // a click brings the channel up; in front, what is shown goes
    assert_eq!(r.app.model.active, 1);
    r.core(connected(3));
    r.h.take_fronted();
    let clicked = r.calls.borrow().note_clicked.clone().unwrap();
    clicked(3);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    assert_eq!(r.app.model.active, 3);
    assert_eq!(r.h.take_fronted(), [main]);
    assert_eq!(r.calls.borrow().notes.len(), 1);
    r.h.set_active(true);
    r.event(main, AppEvent::Activated);
    assert_eq!(shown(&r), []);
}

#[test]
fn received_text_is_told_together_and_not_too_often() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(2, "DL1ABC");
    let main = r.main;
    let due = |r: &mut Rig, after: u64| {
        let at = Instant::now() + Duration::from_secs(after);
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            r.app.notes_due(cx, at);
            Flow::Continue
        });
    };
    r.h.set_active(false);
    // not asked for
    r.core(received(2, "Hallo\n"));
    due(&mut r, 10);
    assert_eq!(shown(&r), []);

    r.app.config.notifications.insert(SoundEvent::RxInactive, true);
    r.core(received(2, "Hallo\n"));
    r.core(received(2, "\n"));
    r.core(received(2, "wie geht's?\n"));
    // (the active channel's text has a setting of its own)
    r.core(received(1, "x\n"));
    due(&mut r, 0);
    assert_eq!(shown(&r), []);
    due(&mut r, 3);
    let told = shown(&r);
    assert_eq!(told.len(), 1);
    assert_eq!((&told[0].0[..], told[0].2), ("DL1ABC", 2));
    assert!(told[0].1.starts_with("Hallo\n") && told[0].1.contains("wie geht's?"), "{told:?}");
    // the next one a minute later
    r.core(received(2, "noch da?\n"));
    due(&mut r, 40);
    assert_eq!(shown(&r), []);
    due(&mut r, 70);
    assert_eq!(shown(&r), [("DL1ABC".into(), "noch da?\n".into(), 2)]);
    // the user came to the program meanwhile
    r.core(received(2, "hm\n"));
    r.h.set_active(true);
    r.event(main, AppEvent::Activated);
    r.h.set_active(false);
    due(&mut r, 200);
    assert_eq!(shown(&r), []);
}

/// Settings › Sounds: the notification of each event there is one of.
#[test]
fn notifications_are_set_by_event() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::SETTINGS_ITEM);
    let s = r.form(settings::FORM);
    let state = |r: &mut Rig, e: SoundEvent| {
        let i = SoundEvent::ALL.iter().position(|&x| x == e);
        crate::controls::set_selected(r.root(s), sounds::EVENT, i);
        r.event(s, AppEvent::Control(Event::Change(sounds::EVENT.into())));
        (ui::enabled(r.root(s), sounds::NOTIFY), ui::checked(r.root(s), sounds::NOTIFY))
    };
    assert_eq!(state(&mut r, SoundEvent::ConnectedIn), (true, true));
    assert_eq!(state(&mut r, SoundEvent::Tx), (false, false));
    assert_eq!(state(&mut r, SoundEvent::RxInactive), (true, false));
    ui::set_checked(r.root(s), sounds::NOTIFY, true);
    r.click(s, sounds::NOTIFY);
    assert_eq!(state(&mut r, SoundEvent::Tx), (false, false));
    assert_eq!(state(&mut r, SoundEvent::RxInactive), (true, true));
    r.close(s, DialogResult::Ok);
    let on = |e| r.app.config.notifies(e);
    assert!(on(SoundEvent::ConnectedIn) && on(SoundEvent::RxInactive) && on(SoundEvent::Ring));
    assert!(!on(SoundEvent::Tx) && !on(SoundEvent::RxActive));
}
