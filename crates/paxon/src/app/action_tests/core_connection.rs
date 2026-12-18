//! File › Core connection: the core on another computer, from an access line pasted in.

use super::*;
use paxon::forms::core_connection::id as conn;
use paxon::link::CoreChoice;

const CORE: &str = "6m3jrlmhm7cphmsmkvyib7j4se";

/// The access line fills in the fields and is taken out; one that does not read says why and
/// holds OK back; OK keeps the relay and the core ID next to the settings.
#[test]
fn an_access_line_fills_in_the_core_elsewhere() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(settings.clone()));
    r.menu(main_win::CORE_CONNECTION_ITEM);
    let d = r.form(conn::FORM);
    ui::set_checked(r.root(d), conn::REMOTE, true);
    r.click(d, conn::REMOTE);
    ui::set_text(r.root(d), conn::ACCESS, "paxon://connect?name=laptop");
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    let note = r.root(d).find(conn::NOTE).unwrap().caption().to_string();
    assert!(note.contains("no valid key"), "{note}");
    assert!(!ui::enabled(r.root(d), conn::OK));

    let line = format!(
        "paxon://connect?name=laptop&key={}&relay=wss%3A%2F%2Frelay.example.org&core={CORE}",
        "ab".repeat(32)
    );
    ui::set_text(r.root(d), conn::ACCESS, &format!(" {line} "));
    r.event(d, AppEvent::Control(Event::Change(conn::ACCESS.into())));
    assert_eq!(ui::text(r.root(d), conn::ACCESS), "");
    assert_eq!(ui::text(r.root(d), conn::NAME), "laptop");
    assert_eq!(ui::text(r.root(d), conn::RELAY), "wss://relay.example.org");
    assert_eq!(ui::text(r.root(d), conn::CORE), CORE);
    assert_eq!(ui::text(r.root(d), conn::ADDRESS), "");
    assert!(ui::enabled(r.root(d), conn::OK));
    r.press(d, conn::OK);
    let c = CoreChoice::load(&settings);
    assert!(c.remote);
    assert_eq!((c.relay.as_str(), c.core.as_str()), ("wss://relay.example.org", CORE));
    assert_eq!(c.key().map(|k| *k.as_bytes()), Some([0xab; 32]));
}
