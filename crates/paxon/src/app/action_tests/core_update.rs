//! A core on another computer older than the window: the button left of the core switcher
//! updates it, and the core switcher, Update; the answer of the request is told.

use super::*;

/// The window on a core on another computer of version `program`.
fn remote(r: &mut Rig, program: &str) {
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "pi:9453".into(),
        local: false,
        connected: true,
        generation: 0,
        program: program.into(),
        refused: false,
    });
    let main = r.main;
    r.event(main, AppEvent::Wake);
}

fn message(r: &mut Rig) -> String {
    let msg = r.form(msg_box::FORM);
    r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string()
}

/// The caption of the button in the menu bar and its hint, if that shows.
fn button(r: &mut Rig) -> Option<(String, String)> {
    let main = r.main;
    let item = r.root(main).find_item(main_win::UPDATE_BUTTON).unwrap();
    item.visible.then(|| (item.caption.clone(), item.hint.clone()))
}

/// The answer of the core asked.
fn answered(r: &mut Rig) -> String {
    let (main, start) = (r.main, portable::time::Instant::now());
    while r.h.find(msg_box::FORM).is_none() {
        assert!(start.elapsed() < std::time::Duration::from_secs(10), "no answer");
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.event(main, AppEvent::Wake);
    }
    message(r)
}

#[test]
fn an_older_core_is_updated_by_the_button() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    // the core chosen in the core switcher has no key: the request goes nowhere (no
    // network)
    let settings = dir.path().join("paxon.toml");
    let choice = |address: &str| crate::link::CoreChoice {
        remote: true,
        address: address.into(),
        name: "laptop".into(),
        ..Default::default()
    };
    choice("pi:9453").save(&settings).unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    // chosen anew while the window runs: counts from the next start (CC-39)
    choice("elsewhere:9453").save(&settings).unwrap();
    let main = r.main;
    assert_eq!(r.action(main_win::CORE_UPDATE, "Enabled"), Some(false));
    assert_eq!(button(&mut r), None);
    remote(&mut r, "4.0.1");
    assert_eq!(r.action(main_win::CORE_UPDATE, "Enabled"), Some(true));
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "asked without a click");
    // named as in the core switcher
    let (caption, hint) = button(&mut r).expect("the button");
    let core = format!("Core {}", update::current_version());
    assert_eq!(caption, core);
    assert!(hint.contains(" pi ") && hint.contains(" 4.0.1 "), "{hint}");
    // a click sends the request without a question, also with a connection (the core keeps
    // it); the answer is told
    r.connect(1, "TEST2");
    r.click(main, main_win::UPDATE_BUTTON);
    assert!(answered(&mut r).contains("pi:9453: no key"));
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);

    // the core switcher, Update asks
    r.menu(main_win::CORE_UPDATE_ITEM);
    let text = message(&mut r);
    assert!(text.contains(" pi ") && text.contains("(4.0.1)"), "{text}");
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    let text = answered(&mut r);
    assert!(text.contains("pi:9453: no key"), "{text}");

    // the core installs: no message, the button is grey and says so until the link changes
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    let grey = |r: &mut Rig| !r.root(main).find_item(main_win::UPDATE_BUTTON).unwrap().enabled;
    assert!(!grey(&mut r));
    let mine = update::current_version();
    r.app.ui.core_updates.started(&mine);
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "told in a message");
    let (caption, hint) = button(&mut r).expect("the button");
    assert_eq!((caption, grey(&mut r)), (core.clone(), true));
    assert_eq!(hint, i18n::tr!(i18n::update::CORE_UPDATE_STARTED, "pi", &mine));
    remote(&mut r, "4.0.2");
    assert!(!grey(&mut r) && button(&mut r).unwrap().1.contains(" 4.0.2 "));

    // a new version of the window itself comes first
    r.app.ui.updates.checked(false, "v99.0.1");
    r.event(main, AppEvent::Wake);
    assert_eq!(button(&mut r).unwrap().0, "99.0.1");
    r.app.ui.updates.checked(false, "v4.0.1");
    r.event(main, AppEvent::Wake);
    assert_eq!(button(&mut r).unwrap().0, core);

    // the core of this version: nothing to offer, nothing to choose
    remote(&mut r, &update::current_version());
    assert_eq!(button(&mut r), None);
    assert_eq!(r.action(main_win::CORE_UPDATE, "Enabled"), Some(false));
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());
}
