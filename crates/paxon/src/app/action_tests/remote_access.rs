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

/// With the core of this computer: the computers listed with when they connected last, one
/// allowed in a window of its own (its access line as a QR code and as text), one blocked.
#[test]
fn computers_are_allowed_and_blocked_through_the_core() {
    use crate::forms::allow_client::id as allow;
    use i18n::form::allow_client as ta;
    use i18n::form::remote_access as t;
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
        [Command::ListClients { request }, Command::ProgramServers { .. }] => *request,
        sent => panic!("{sent:?}"),
    };
    let laptop = paxcore::RemoteClient {
        name: "laptop".into(),
        created: "2026-12-18".into(),
        ..Default::default()
    };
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
    let listed = rows(&mut r);
    assert!(listed[0].starts_with("laptop ") && listed[0].contains(t::NEVER.text()), "{listed:?}");
    // a computer allowed in a window of its own
    r.click(d, remote::ALLOW);
    let w = r.form(allow::FORM);
    assert!(!ui::enabled(r.root(w), allow::ALLOW), "no name yet");
    // the width of the picture of the code (1: white, no code)
    let code = |r: &mut Rig| match r.root(w).find(allow::IMAGE).unwrap().picture().map(|p| &**p) {
        Some(widgets::images::Picture::Bitmap(g)) => g.width,
        p => panic!("{p:?}"),
    };
    assert_eq!(code(&mut r), 1);
    let name = |r: &mut Rig, name: &str| {
        ui::set_text(r.root(w), allow::NAME, name);
        r.event(w, AppEvent::Control(Event::Change(allow::NAME.into())));
    };
    // a name given again: its computer gets a new key
    name(&mut r, "laptop");
    assert_eq!(caption(r.root(w), allow::NOTE), ta::REPLACES.text());
    name(&mut r, "phone");
    assert_eq!(caption(r.root(w), allow::NOTE), ta::NAME_NOTE.text());
    assert!(ui::enabled(r.root(w), allow::ALLOW));
    assert!(!ui::enabled(r.root(w), allow::COPY));
    r.click(w, allow::ALLOW);
    let request = match r.core.take_sent().as_slice() {
        [Command::AddClient { request, name }] if name == "phone" => *request,
        sent => panic!("{sent:?}"),
    };
    assert!(!ui::enabled(r.root(w), allow::ALLOW), "asked once");
    let phone = paxcore::RemoteClient {
        name: "phone".into(),
        created: "2026-12-18".into(),
        connected: true,
        ..Default::default()
    };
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
            push: false,
        }),
        reach: None,
    });
    // its access line as a QR code and as text
    assert!(code(&mut r) > 1);
    let line = ui::text(r.root(w), allow::LINE);
    let a = paxon_link::access::Access::parse(&line).unwrap();
    assert_eq!(a.name, "phone");
    let (url, core) = a.relay.unwrap();
    assert_eq!((url.as_str(), core.to_string().as_str()), ("wss://relay.example.org", CORE));
    assert!(ui::enabled(r.root(w), allow::COPY));
    assert_eq!(caption(r.root(w), allow::NOTE), ta::NOTE.text());
    assert!(rows(&mut r)[1].contains(t::CONNECTED_NOW.text()));
    // another name: the line no longer stands
    name(&mut r, "tablet");
    assert!(ui::text(r.root(w), allow::LINE).is_empty());
    assert_eq!(code(&mut r), 1, "white again");
    // refused: said in the window
    r.click(w, allow::ALLOW);
    let request = match r.core.take_sent().as_slice() {
        [Command::AddClient { request, .. }] => *request,
        sent => panic!("{sent:?}"),
    };
    r.core(CoreEvent::Clients {
        request,
        clients: vec![],
        key: None,
        error: "disk full".into(),
        relay: None,
        reach: None,
    });
    assert!(caption(r.root(w), allow::NOTE).contains("disk full"));
    assert!(ui::text(r.root(w), allow::LINE).is_empty());
    r.press(w, allow::CLOSE);
    assert_eq!(rows(&mut r).len(), 0);
    // the first blocked
    r.core(CoreEvent::Clients {
        request,
        clients: vec![paxcore::RemoteClient { name: "laptop".into(), ..Default::default() }],
        key: None,
        error: String::new(),
        relay: None,
        reach: None,
    });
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
            push: false,
        }),
        reach: None,
    });
    let state = r.root(d).find(remote::RELAY_STATE).unwrap().caption().to_string();
    assert!(state.contains("abcdefghijklmnopqrstuvwxyz"), "{state}");
    r.press(d, remote::OK);
    assert_eq!(r.app.config.general.relay, "wss://relay.example.org");
}

/// Two channels, and the dialog open.
fn with_channels<'a>(fonts: &'a Fonts, settings: config::Programs) -> (Rig<'a>, FormId) {
    let mut r = Rig::new(fonts);
    for (n, name) in [(0, "KISS COM3"), (1, "AXUDP DB0ABC")] {
        r.core(CoreEvent::PortStatus {
            port: paxcore::PortId(n),
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(paxcore::PortInfo {
                name: name.into(),
                id: name.split(' ').next().unwrap().into(),
                ready_text: String::new(),
                ..Default::default()
            }),
        });
    }
    r.app.config.programs = settings;
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    (r, d)
}

/// The answer to the last question how the servers stand.
fn servers_told(r: &mut Rig, kiss: paxcore::ProgramServerState) {
    let asked = |c: &Command| match c {
        Command::ProgramServers { request } => Some(*request),
        _ => None,
    };
    let request = r.core.take_sent().iter().rev().find_map(asked).expect("asked");
    r.core(CoreEvent::ProgramServers { request, kiss, agwpe: Default::default() });
}

/// The servers for other programs: switched on with a port and a channel, kept and applied at
/// once, and how they stand then shown.
#[test]
fn the_servers_for_other_programs() {
    use i18n::form::remote_access as t;
    const KISS: remote::ServerIds = remote::KISS;
    const AGWPE: remote::ServerIds = remote::AGWPE;
    let fonts = crate::resources::fonts();
    let (mut r, d) = with_channels(&fonts, config::Programs::default());
    let rows = |r: &mut Rig, list: &str| {
        let lv = r.root(d).find_list(list).unwrap();
        lv.rows.iter().map(|row| row.cells.join(" ")).collect::<Vec<_>>()
    };
    assert!(!ui::checked(r.root(d), KISS.on) && !ui::enabled(r.root(d), KISS.port));
    assert_eq!(ui::text(r.root(d), KISS.port), "8001");
    assert_eq!(ui::text(r.root(d), AGWPE.port), "8000");
    servers_told(&mut r, Default::default());
    // switched on
    ui::set_checked(r.root(d), KISS.on, true);
    r.click(d, KISS.on);
    assert!(ui::enabled(r.root(d), KISS.port) && ui::checked(r.root(d), KISS.here));
    assert_eq!(caption(r.root(d), KISS.state), t::REACH_PENDING.text());
    // no port, and that of the other server
    let port = |r: &mut Rig, port: &str| {
        ui::set_text(r.root(d), KISS.port, port);
        r.event(d, AppEvent::Control(Event::Change(KISS.port.into())));
    };
    for wrong in ["", "0", "65536"] {
        port(&mut r, wrong);
        assert_eq!(caption(r.root(d), KISS.state), t::PROGRAMS_BAD_PORT.text());
        assert!(!ui::enabled(r.root(d), remote::OK) && !ui::enabled(r.root(d), remote::APPLY));
    }
    port(&mut r, "8000");
    assert!(ui::enabled(r.root(d), remote::OK), "the other one is off");
    ui::set_checked(r.root(d), AGWPE.on, true);
    r.click(d, AGWPE.on);
    assert_eq!(caption(r.root(d), KISS.state), t::PROGRAMS_SAME_PORT.text());
    assert!(!ui::enabled(r.root(d), remote::OK));
    ui::set_checked(r.root(d), AGWPE.on, false);
    r.click(d, AGWPE.on);
    // only from some addresses of the network
    assert!(!ui::enabled(r.root(d), KISS.allowed));
    ui::set_checked(r.root(d), KISS.here, false);
    ui::set_checked(r.root(d), KISS.network, true);
    r.click(d, KISS.network);
    assert!(ui::enabled(r.root(d), KISS.allowed));
    let allowed = |r: &mut Rig, text: &str| {
        ui::set_text(r.root(d), KISS.allowed, text);
        r.event(d, AppEvent::Control(Event::Change(KISS.allowed.into())));
    };
    allowed(&mut r, "192.168.1.0/24, laptop");
    assert_eq!(caption(r.root(d), KISS.state), i18n::tr!(t::PROGRAMS_BAD_ADDRESS, "laptop"));
    assert!(!ui::enabled(r.root(d), remote::OK));
    allowed(&mut r, "192.168.1.0/24; 10.0.0.5,");
    assert!(ui::enabled(r.root(d), remote::OK));
    // one channel, which is the first one then
    crate::controls::set_selected(r.root(d), KISS.radio, Some(2));
    r.event(d, AppEvent::Control(Event::Change(KISS.radio.into())));
    assert_eq!(rows(&mut r, KISS.numbers), ["0 AXUDP DB0ABC"]);
    ui::set_checked(r.root(d), KISS.sent, true);
    r.click(d, KISS.sent);
    r.click(d, remote::APPLY);
    let kiss = config::ProgramServer {
        on: true,
        port: 8000,
        network: true,
        allowed: vec!["192.168.1.0/24".into(), "10.0.0.5".into()],
        radio: "AXUDP DB0ABC".into(),
        sent: true,
    };
    assert_eq!(r.app.config.programs.kiss, kiss);
    assert!(!r.app.config.programs.agwpe.on);
    // how it stands
    let running = paxcore::ProgramServerState {
        listen: "127.0.0.1:8000".into(),
        listening: true,
        radios: vec!["AXUDP DB0ABC".into()],
        ..Default::default()
    };
    let ask = |r: &mut Rig| {
        r.app.program_servers_lost();
        let main = r.main;
        r.event(main, AppEvent::Wake);
    };
    let state = |r: &mut Rig| caption(r.root(d), KISS.state).to_string();
    servers_told(&mut r, running.clone());
    assert_eq!(state(&mut r), i18n::tr!(t::PROGRAMS_RUNNING, "127.0.0.1:8000"));
    ask(&mut r);
    let program = |n: usize| paxcore::ConnectedProgram {
        address: format!("127.0.0.1:{n}"),
        links: vec!["DL1ABC-7 > DB0ABC".to_string(); n - 1],
    };
    let programs = (1..6).map(program).collect();
    servers_told(&mut r, paxcore::ProgramServerState { programs, ..running.clone() });
    let text = state(&mut r);
    let named = "127.0.0.1:1, 127.0.0.1:2 (DL1ABC-7 > DB0ABC), \
                 127.0.0.1:3 (DL1ABC-7 > DB0ABC, +1), +2";
    assert!(text.contains(named) && !text.contains("127.0.0.1:4"), "{text}");
    ask(&mut r);
    let failed =
        paxcore::ProgramServerState { listening: false, error: "in use".into(), ..running };
    servers_told(&mut r, failed.clone());
    assert_eq!(state(&mut r), i18n::tr!(t::PROGRAMS_FAILED, "in use"));
    ask(&mut r);
    servers_told(&mut r, paxcore::ProgramServerState { device_port: true, ..failed });
    assert_eq!(state(&mut r), i18n::tr!(t::PROGRAMS_DEVICE, 8000));
}

/// A channel lent to another Paxon is not offered; it stays where it is chosen, with its name.
#[test]
fn the_servers_do_not_offer_a_lent_channel() {
    let fonts = crate::resources::fonts();
    let (mut r, d) = with_channels(&fonts, config::Programs::default());
    let offered = |r: &mut Rig, d| crate::controls::items(r.root(d), remote::KISS.radio);
    assert_eq!(offered(&mut r, d).len(), 3);
    r.press(d, remote::OK);
    let t = config::TncSettings { port: "COM3".into(), ..Default::default() };
    let lent = config::Device::new(config::DeviceKind::Kiss(t));
    r.app.config.devices = vec![config::Device { lent: true, ..lent }];
    r.app.model.ports.devices = vec![paxcore::PortId(0)];
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert_eq!(offered(&mut r, d)[1..], ["AXUDP DB0ABC"]);
    r.press(d, remote::OK);
    r.app.config.programs.agwpe.radio = "KISS".into();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert_eq!(offered(&mut r, d)[1..], ["KISS COM3", "AXUDP DB0ABC"]);
    assert_eq!(crate::controls::selected(r.root(d), remote::AGWPE.radio), Some(1));
}

/// A channel whose device is gone stays chosen; a channel renamed takes its server along; a
/// core of before has no such servers, and the settings stay.
#[test]
fn the_channel_of_a_server_stays() {
    let fonts = crate::resources::fonts();
    let mut settings = config::Programs::default();
    (settings.kiss.on, settings.kiss.radio) = (true, "SIXPACK:COM9".into());
    let (mut r, d) = with_channels(&fonts, settings.clone());
    assert_eq!(crate::controls::selected(r.root(d), remote::KISS.radio), Some(3));
    r.press(d, remote::OK);
    assert_eq!(r.app.config.programs, settings);
    r.app.program_servers_follow(&[("SIXPACK:COM9".into(), "SIXPACK:COM7".into())]);
    assert_eq!(r.app.config.programs.kiss.radio, "SIXPACK:COM7");
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    assert!(!r.core.take_sent().iter().any(|c| matches!(c, Command::ProgramServers { .. })));
    assert!(!ui::enabled(r.root(d), remote::KISS.on));
    let old = i18n::form::remote_access::PROGRAMS_OLD.text();
    assert_eq!(caption(r.root(d), remote::KISS.state), old);
    assert!(ui::enabled(r.root(d), remote::OK));
    r.press(d, remote::OK);
    assert!(r.app.config.programs.kiss.on);
}

/// The window works with the core "Pi" on another computer, reached at its address with the key
/// `laptop`, and the dialog is open.
fn on_pi<'a>(
    fonts: &'a Fonts,
    dir: &std::path::Path,
    general: config::General,
) -> (Rig<'a>, FormId) {
    use crate::link::{CoreChoice, Favorite, Favorites};
    let settings = dir.join("paxon.toml");
    let choice = CoreChoice {
        remote: true,
        address: "pi:7040".into(),
        name: "laptop".into(),
        key: KEY.into(),
        ..Default::default()
    };
    choice.save(&settings).unwrap();
    Favorites { cores: vec![Favorite::of(&choice, "Pi")] }.save(&settings).unwrap();
    let config = config::Config { general, ..Default::default() };
    let mut r = Rig::with(fonts, config, Some(settings));
    *r.core.link.lock().unwrap() = Some(paxcore::LinkState {
        address: "pi:7040".into(),
        local: false,
        connected: true,
        generation: 0,
        program: String::new(),
        refused: false,
    });
    *r.core.by_relay.lock().unwrap() = Some(false);
    r.core.take_sent();
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    (r, d)
}

/// The question open, answered with `result`; its text.
fn answered(r: &mut Rig, result: DialogResult) -> String {
    let m = r.form(msg_box::FORM);
    let text = caption(r.root(m), msg_box::MESSAGE).to_string();
    r.close(m, result);
    text
}

/// On another computer: named in the title and the texts, and what takes this window its way
/// there is asked first, with OK and with Apply.
#[test]
fn the_access_of_another_computer_asks_before_it_shuts_this_window_out() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let general =
        config::General { listen: "0.0.0.0".into(), core_keep_running: true, ..Default::default() };
    let (mut r, d) = on_pi(&fonts, dir.path(), general);
    assert!(r.root(d).window().unwrap().caption.ends_with(" – Pi"));
    assert_eq!(caption(r.root(d), remote::ONLY_HERE), "Nur Pi");
    assert!(caption(r.root(d), remote::RELAY_NOTE).contains("Pi"));
    // the relay as well: nothing is lost
    ui::set_checked(r.root(d), remote::RELAY, true);
    r.click(d, remote::RELAY);
    r.click(d, remote::APPLY);
    assert!(!r.app.questions_open());
    assert_eq!(r.app.config.general.relay, "wss://relay.paxon.app");
    // no longer in the network: No keeps the dialog and the settings
    ui::set_checked(r.root(d), remote::NETWORK, false);
    ui::set_checked(r.root(d), remote::ONLY_HERE, true);
    r.click(d, remote::ONLY_HERE);
    r.click(d, remote::APPLY);
    assert_eq!(r.app.config.general.listen, "0.0.0.0", "asked first");
    let text = answered(&mut r, DialogResult::No);
    assert!(text.contains("Pi") && text.ends_with("Trotzdem ändern?"), "{text}");
    assert_eq!(r.app.config.general.listen, "0.0.0.0");
    r.press(d, remote::OK);
    answered(&mut r, DialogResult::No);
    assert!(r.h.find(remote::FORM).is_some());
    assert_eq!(r.app.config.general.listen, "0.0.0.0");
    // Yes: applied, and not asked again
    r.click(d, remote::APPLY);
    answered(&mut r, DialogResult::Yes);
    assert_eq!(r.app.config.general.listen, "");
    // the core with its last window: OK, Yes
    ui::set_checked(r.root(d), remote::RUN_BACKGROUND, false);
    ui::set_checked(r.root(d), remote::RUN_WINDOW, true);
    r.click(d, remote::RUN_WINDOW);
    r.press(d, remote::OK);
    let text = answered(&mut r, DialogResult::Yes);
    assert!(text.contains("letzten Fenster"), "{text}");
    assert!(!r.app.config.general.core_keep_running);
    assert!(r.h.find(remote::FORM).is_none(), "closed with OK");
}

/// The core on another computer is stopped only after a question.
#[test]
fn another_computers_core_is_stopped_after_a_question() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let (mut r, d) = on_pi(&fonts, dir.path(), config::General::default());
    let stopped = |r: &mut Rig| {
        r.core.take_sent().iter().any(|c| matches!(c, Command::Shutdown { keep_links: true }))
    };
    r.click(d, remote::STOP);
    answered(&mut r, DialogResult::No);
    assert!(!stopped(&mut r));
    r.click(d, remote::STOP);
    answered(&mut r, DialogResult::Yes);
    assert!(stopped(&mut r));
}

/// Computers are allowed and blocked on another computer too; this window's own key only after
/// a question. A core of before lets nobody but its own window do it, which the dialog says.
#[test]
fn computers_are_allowed_and_blocked_on_another_computer() {
    use crate::forms::allow_client::id as allow;
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let (mut r, d) = on_pi(&fonts, dir.path(), config::General::default());
    let list = |r: &mut Rig| {
        let named = |n: &str| paxcore::RemoteClient { name: n.into(), ..Default::default() };
        // (the answer to what was asked last)
        r.core(CoreEvent::Clients {
            request: paxcore::RequestId(r.app.last_request),
            clients: vec![named("phone"), named("Laptop")],
            key: None,
            error: String::new(),
            relay: None,
            reach: None,
        });
    };
    list(&mut r);
    let block = |r: &mut Rig, row: usize| {
        widgets::lists::select_row(r.root(d).find_list_mut(remote::CLIENTS).unwrap(), Some(row));
        r.event(d, AppEvent::Control(Event::Change(remote::CLIENTS.into())));
        r.click(d, remote::REMOVE);
    };
    let changed = |r: &mut Rig| {
        let sent = r.core.take_sent();
        let name = |c: &Command| match c {
            Command::AddClient { name, .. } => Some(format!("+{name}")),
            Command::RemoveClient { name, .. } => Some(format!("-{name}")),
            _ => None,
        };
        sent.iter().filter_map(name).collect::<Vec<_>>()
    };
    block(&mut r, 0);
    assert_eq!(changed(&mut r), ["-phone"]);
    block(&mut r, 1);
    let text = answered(&mut r, DialogResult::No);
    assert!(text.contains("„Laptop“") && text.contains("Pi"), "{text}");
    assert!(changed(&mut r).is_empty());
    block(&mut r, 1);
    answered(&mut r, DialogResult::Yes);
    assert_eq!(changed(&mut r), ["-Laptop"]);
    // a new key: another computer's at once, the own one after the question
    r.click(d, remote::ALLOW);
    let w = r.form(allow::FORM);
    let add = |r: &mut Rig, name: &str| {
        ui::set_text(r.root(w), allow::NAME, name);
        r.event(w, AppEvent::Control(Event::Change(allow::NAME.into())));
        r.click(w, allow::ALLOW);
    };
    add(&mut r, "laptop");
    answered(&mut r, DialogResult::No);
    assert!(changed(&mut r).is_empty() && ui::enabled(r.root(w), allow::ALLOW));
    add(&mut r, "laptop");
    answered(&mut r, DialogResult::Yes);
    assert_eq!(changed(&mut r), ["+laptop"]);
    assert!(!ui::enabled(r.root(w), allow::ALLOW), "asked once");
    list(&mut r);
    add(&mut r, "tablet");
    assert_eq!(changed(&mut r), ["+tablet"]);
    r.press(w, allow::CLOSE);
    r.press(d, remote::OK);
    // a core of before
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    list(&mut r);
    assert!(!ui::enabled(r.root(d), remote::ALLOW) && ui::enabled(r.root(d), remote::CLIENTS));
    assert!(caption(r.root(d), remote::NOTE).contains("an Pi selbst"));
}

/// The core is connected anew without the answer to Allow: the button can be clicked again, and
/// the computers are asked for again.
#[test]
fn a_computer_can_be_allowed_after_the_core_was_lost() {
    use crate::forms::allow_client::id as allow;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    r.menu(main_win::REMOTE_ACCESS_ITEM);
    let d = r.form(remote::FORM);
    r.click(d, remote::ALLOW);
    let w = r.form(allow::FORM);
    ui::set_text(r.root(w), allow::NAME, "phone");
    r.event(w, AppEvent::Control(Event::Change(allow::NAME.into())));
    r.click(w, allow::ALLOW);
    assert!(!ui::enabled(r.root(w), allow::ALLOW));
    // the answer to the question for the list is none to this
    told(&mut r, None);
    r.click(w, allow::NAME);
    assert!(!ui::enabled(r.root(w), allow::ALLOW), "still asked");
    r.core.link.lock().unwrap().as_mut().unwrap().generation = 1;
    r.event(main, AppEvent::Wake);
    assert!(ui::enabled(r.root(w), allow::ALLOW));
    let note = caption(r.root(w), allow::NOTE);
    assert!(note.contains(i18n::main::CORE_REQUEST_LOST.text()), "{note}");
    let sent = r.core.take_sent();
    assert!(sent.iter().any(|c| matches!(c, Command::ListClients { .. })), "{sent:?}");
}

/// The computer's service has data of an earlier setup: the window asks what becomes of them,
/// and with Cancel nothing is done.
#[test]
fn a_service_with_data_is_asked_about() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.service_has_data();
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert_eq!(text, i18n::form::main::CORE_SERVICE_THERE.text().replace('\r', "\n"));
    r.close(msg, DialogResult::Cancel);
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());
}
