//! A core on another computer older than the window: offered an update once per version,
//! again in the core switcher, Update; the answer of the request is told.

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

#[test]
fn an_older_core_is_offered_an_update_once() {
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
    remote(&mut r, "4.0.1");
    assert_eq!(r.action(main_win::CORE_UPDATE, "Enabled"), Some(true));
    r.event(main, AppEvent::Wake);
    let text = message(&mut r);
    // named as in the core switcher, the version as a number
    assert!(text.contains(" pi ") && text.contains("(4.0.1)"), "{text}");
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::No);
    // once per version
    remote(&mut r, "4.0.1");
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());

    // the core switcher, Update asks again; Yes sends the request, whose answer is told
    r.menu(main_win::CORE_UPDATE_ITEM);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    let start = std::time::Instant::now();
    while r.h.find(msg_box::FORM).is_none() {
        assert!(start.elapsed() < std::time::Duration::from_secs(10), "no answer");
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.event(main, AppEvent::Wake);
    }
    let text = message(&mut r);
    assert!(text.contains("pi:9453: no key"), "{text}");

    // the core of this version: nothing to offer, nothing to choose
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    remote(&mut r, &update::current_version());
    assert_eq!(r.action(main_win::CORE_UPDATE, "Enabled"), Some(false));
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());
}
