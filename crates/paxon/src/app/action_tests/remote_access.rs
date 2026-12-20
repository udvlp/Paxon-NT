//! The core switcher, Reachable from other computers: the core's address for other computers
//! and the clients' keys.

use super::*;
use crate::forms::remote_access::id as remote;

/// The answer of the core to the dialog's question, with how other computers reach it.
fn told(r: &mut Rig, reach: Option<paxcore::Reach>) {
    let request = r
        .core
        .take_sent()
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::ListClients { request } => Some(*request),
            _ => None,
        })
        .expect("asked");
    r.core(CoreEvent::Clients {
        request,
        clients: vec![],
        key: None,
        error: String::new(),
        relay: None,
        reach,
    });
}

/// In the local network or this computer only: kept in the settings, applied at once (Apply),
/// and how other computers reach the core then shown; the address itself under More.
#[test]
fn the_network_is_chosen_and_applied_at_once() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    // this computer only; the address under More
    assert!(ui::checked(r.root(d), remote::ONLY_HERE));
    assert!(!r.root(d).find(remote::LISTEN).unwrap().visible);
    told(&mut r, Some(paxcore::Reach::default()));
    assert_eq!(caption(r.root(d), remote::REACH), "");
    // the local network: applied
    ui::set_checked(r.root(d), remote::ONLY_HERE, false);
    ui::set_checked(r.root(d), remote::NETWORK, true);
    r.click(d, remote::NETWORK);
    let pending = caption(r.root(d), remote::REACH);
    assert_eq!(pending, i18n::form::remote_access::REACH_PENDING.text());
    r.click(d, remote::APPLY);
    assert_eq!(r.app.config.general.listen, "0.0.0.0");
    assert!(r.h.find(remote::FORM).is_some(), "Apply keeps the dialog open");
    let at = paxcore::Reach {
        listen: "0.0.0.0:7040".into(),
        listening: true,
        addresses: vec!["192.168.0.34".into()],
        port: 7040,
        ..Default::default()
    };
    told(&mut r, Some(at.clone()));
    let text = caption(r.root(d), remote::REACH);
    assert!(text.contains("192.168.0.34") && text.contains("7040"), "{text}");
    // the port taken: said, and tried again
    told_again(&mut r, d, paxcore::Reach { listening: false, error: "in use".into(), ..at });
    let text = caption(r.root(d), remote::REACH);
    assert!(text.contains("in use"), "{text}");
    // another address under More, kept with OK
    r.click(d, remote::MORE);
    assert!(r.root(d).find(remote::LISTEN).unwrap().visible);
    assert!(!r.root(d).find(remote::MORE).unwrap().visible);
    ui::set_text(r.root(d), remote::LISTEN, " 0.0.0.0:9453 ");
    r.press(d, remote::OK);
    assert_eq!(r.app.config.general.listen, "0.0.0.0:9453");
    // shown under More when the dialog opens again
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert!(ui::checked(r.root(d), remote::NETWORK));
    assert!(r.root(d).find(remote::LISTEN).unwrap().visible);
    // an older core tells nothing of it: from its next start
    told(&mut r, None);
    assert_eq!(caption(r.root(d), remote::REACH), "");
    ui::set_checked(r.root(d), remote::NETWORK, false);
    ui::set_checked(r.root(d), remote::ONLY_HERE, true);
    r.click(d, remote::ONLY_HERE);
    assert_eq!(caption(r.root(d), remote::REACH), "");
    r.press(d, remote::OK);
    assert_eq!(r.app.config.general.listen, "");
}

/// Asks again (Apply) and gives the answer `reach`.
fn told_again(r: &mut Rig, d: FormId, reach: paxcore::Reach) {
    r.click(d, remote::APPLY);
    told(r, Some(reach));
}

/// An address fixed on the core's command line is shown and cannot be changed here.
#[test]
fn an_address_of_the_command_line_stays() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    let fixed = paxcore::Reach {
        listen: "192.168.0.34:7040".into(),
        listening: true,
        addresses: vec!["192.168.0.34".into()],
        port: 7040,
        fixed: true,
        ..Default::default()
    };
    told(&mut r, Some(fixed));
    assert!(caption(r.root(d), remote::REACH).contains("192.168.0.34:7040"));
    assert!(!ui::enabled(r.root(d), remote::NETWORK));
    assert!(!ui::enabled(r.root(d), remote::ONLY_HERE));
}

const KEY: &str = "92df58de-c4b7bece-82e1c320-5e6ec795-d2cbda74-8ed08230-2a21c6a3-86ba3e1e";
const CORE: &str = "6m3jrlmhm7cphmsmkvyib7j4se";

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
        program: String::new(),
        refused: false,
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
        relay: None,
        reach: None,
    });
    let rows = |r: &mut Rig| {
        let lv = r.root(d).find_list(remote::CLIENTS).unwrap();
        lv.rows.iter().map(|row| row.cells.join(" ")).collect::<Vec<_>>()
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
        key: Some(KEY.into()),
        error: String::new(),
        relay: Some(paxcore::RelayInfo {
            url: "wss://relay.example.org".into(),
            core_id: CORE.into(),
            online: true,
            error: String::new(),
        }),
        reach: None,
    });
    assert_eq!(ui::text(r.root(d), remote::KEY), KEY);
    // its access line as a QR code
    assert!(ui::enabled(r.root(d), remote::QR));
    r.click(d, remote::QR);
    let q = r.form(crate::forms::qr_code::id::FORM);
    assert!(r.root(q).find(crate::forms::qr_code::id::IMAGE).unwrap().picture().is_some());
    let line = ui::text(r.root(q), crate::forms::qr_code::id::LINE);
    let a = paxon_core::access::Access::parse(&line).unwrap();
    assert_eq!(a.name, "phone");
    let (url, core) = a.relay.unwrap();
    assert_eq!((url.as_str(), core.to_string().as_str()), ("wss://relay.example.org", CORE));
    r.press(q, crate::forms::qr_code::id::OK);
    assert_eq!(rows(&mut r).len(), 2);
    // the first taken back
    widgets::lists::select_row(r.root(d).find_list_mut(remote::CLIENTS).unwrap(), Some(0));
    r.event(d, AppEvent::Control(Event::Change(remote::CLIENTS.into())));
    r.click(d, remote::REMOVE);
    assert!(matches!(
        r.core.take_sent().as_slice(),
        [Command::RemoveClient { name, .. }] if name == "laptop"
    ));
    // refused: the core says why
    r.core(CoreEvent::Clients {
        request,
        clients: vec![],
        key: None,
        error: "disk full".into(),
        relay: None,
        reach: None,
    });
    let note = r.root(d).find(remote::NOTE).unwrap().caption().to_string();
    assert!(note.contains("disk full"), "{note}");
}

/// The relay: offered when turned on (with the link to its privacy policy), refused while its
/// address does not read, the core's state shown, kept in the settings with OK.
#[test]
fn the_relay_is_turned_on_with_its_address() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "127.0.0.1:9453".into(),
        local: true,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert!(!ui::checked(r.root(d), remote::RELAY));
    assert!(!ui::enabled(r.root(d), remote::RELAY_URL));
    let privacy = |r: &mut Rig| r.root(d).find(remote::RELAY_PRIVACY).unwrap().visible;
    assert!(!privacy(&mut r));
    ui::set_checked(r.root(d), remote::RELAY, true);
    r.click(d, remote::RELAY);
    assert_eq!(ui::text(r.root(d), remote::RELAY_URL), "wss://relay.paxon.app");
    assert!(ui::enabled(r.root(d), remote::RELAY_URL));
    // the public relay's privacy policy, in the program's language
    assert!(privacy(&mut r));
    r.click(d, remote::RELAY_PRIVACY);
    assert_eq!(
        r.calls.borrow().urls.last().map(String::as_str),
        Some("https://paxon.app/datenschutz.html#relay")
    );
    ui::set_text(r.root(d), remote::RELAY_URL, "relay.example.org");
    r.event(d, AppEvent::Control(Event::Change(remote::RELAY_URL.into())));
    assert!(!ui::enabled(r.root(d), remote::OK), "no ws:// or wss://");
    ui::set_text(r.root(d), remote::RELAY_URL, "wss://relay.example.org");
    r.event(d, AppEvent::Control(Event::Change(remote::RELAY_URL.into())));
    assert!(ui::enabled(r.root(d), remote::OK));
    assert!(!privacy(&mut r), "another relay has its own policy");
    let request = match r.core.take_sent().iter().find_map(|c| match c {
        Command::ListClients { request } => Some(*request),
        _ => None,
    }) {
        Some(q) => q,
        None => panic!("no ListClients"),
    };
    r.core(CoreEvent::Clients {
        request,
        clients: vec![],
        key: None,
        error: String::new(),
        relay: Some(paxcore::RelayInfo {
            url: "wss://relay.example.org".into(),
            core_id: "abcdefghijklmnopqrstuvwxyz".into(),
            online: true,
            error: String::new(),
        }),
        reach: None,
    });
    let state = r.root(d).find(remote::RELAY_STATE).unwrap().caption().to_string();
    assert!(state.contains("abcdefghijklmnopqrstuvwxyz"), "{state}");
    r.press(d, remote::OK);
    assert_eq!(r.app.config.general.relay, "wss://relay.example.org");
}
