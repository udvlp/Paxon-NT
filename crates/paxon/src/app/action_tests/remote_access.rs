//! File › Remote access: the core's address for other computers and the clients' keys.

use super::*;
use paxon::forms::remote_access::id as remote;

/// Without a core of its own there are no keys; the address is kept in the settings.
#[test]
fn the_address_is_kept_and_keys_need_a_core_of_its_own() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert!(!ui::enabled(r.root(d), remote::ADD));
    assert!(!ui::enabled(r.root(d), remote::CLIENTS));
    let note = r.root(d).find(remote::NOTE).unwrap().caption().to_string();
    assert_eq!(note, i18n::form::remote_access::NOT_SEPARATE.text());
    assert!(!r.core.take_sent().iter().any(|c| matches!(c, Command::ListClients { .. })));
    ui::set_text(r.root(d), remote::LISTEN, " 0.0.0.0:9453 ");
    r.press(d, remote::OK);
    assert_eq!(r.app.config.general.listen, "0.0.0.0:9453");
}

/// With the core of this computer: the keys listed, a new one made and shown, one taken back.
#[test]
fn keys_are_made_and_taken_back_through_the_core() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "127.0.0.1:9453".into(),
        local: true,
        connected: true,
        generation: 0,
    });
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    let request = match r.core.take_sent().as_slice() {
        [Command::ListClients { request }] => *request,
        sent => panic!("{sent:?}"),
    };
    let laptop = paxcore::RemoteClient { name: "laptop".into(), created: "2026-12-18".into() };
    r.core(CoreEvent::Clients {
        request,
        clients: vec![laptop.clone()],
        key: None,
        error: String::new(),
    });
    let rows = |r: &mut Rig| {
        let lv = r.root(d).find(remote::CLIENTS).unwrap();
        lv.list.rows.iter().map(|row| row.cells.join(" ")).collect::<Vec<_>>()
    };
    assert_eq!(rows(&mut r), ["laptop 2026-12-18"]);
    assert!(!ui::enabled(r.root(d), remote::ADD), "no name yet");
    // a new key
    ui::set_text(r.root(d), remote::NAME, "phone");
    r.event(d, AppEvent::Control(Event::Change(remote::NAME.into())));
    assert!(ui::enabled(r.root(d), remote::ADD));
    r.click(d, remote::ADD);
    let request = match r.core.take_sent().as_slice() {
        [Command::AddClient { request, name }] if name == "phone" => *request,
        sent => panic!("{sent:?}"),
    };
    let phone = paxcore::RemoteClient { name: "phone".into(), created: "2026-12-18".into() };
    r.core(CoreEvent::Clients {
        request,
        clients: vec![laptop, phone],
        key: Some("abcd".into()),
        error: String::new(),
    });
    assert_eq!(ui::text(r.root(d), remote::KEY), "abcd");
    assert_eq!(rows(&mut r).len(), 2);
    // the first taken back
    widgets::lists::select_row(&mut r.root(d).find_mut(remote::CLIENTS).unwrap().list, Some(0));
    r.event(d, AppEvent::Control(Event::Change(remote::CLIENTS.into())));
    r.click(d, remote::REMOVE);
    assert!(matches!(
        r.core.take_sent().as_slice(),
        [Command::RemoveClient { name, .. }] if name == "laptop"
    ));
    // refused: the core says why
    r.core(CoreEvent::Clients { request, clients: vec![], key: None, error: "disk full".into() });
    let note = r.root(d).find(remote::NOTE).unwrap().caption().to_string();
    assert!(note.contains("disk full"), "{note}");
}
