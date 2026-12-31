//! The settings of PaxNet (Tools › PaxNet): switched on, changed and off again, beside the open
//! settings and with a core that has none.

use super::*;
use crate::forms::add_device::id as add_dev;
use crate::forms::axudp_device::id as axudp;
use crate::forms::devices::id as dev;
use crate::forms::message_box::id as msg_box;
use crate::forms::node_device::id as node;
use config::{Device, DeviceKind, NodeSettings};

fn axudp(name: &str, port: u32) -> Device {
    Device::new(DeviceKind::Axudp(config::AxudpSettings {
        host: "10.0.0.1".into(),
        name: name.into(),
        remote_port: port,
        local_port: port,
        ..Default::default()
    }))
}

fn rig<'f>(fonts: &'f widgets::Fonts, devices: Vec<Device>) -> Rig<'f> {
    let r = Rig::with(fonts, config::Config { devices, ..Default::default() }, None);
    r.core.take_sent();
    r
}

/// Opens the window with the menu.
fn open(r: &mut Rig) -> FormId {
    r.menu(main_win::NODE_SETTINGS_ITEM);
    r.form(node::FORM)
}

fn set(r: &mut Rig, w: FormId, name: &str, text: &str) {
    crate::controls::set_text(r.root(w), name, text);
}

/// A callsign, and PaxNet is to run.
fn switch_on(r: &mut Rig, w: FormId) {
    set(r, w, node::CALL, "DB0ABC");
    crate::controls::set_checked(r.root(w), node::RUNNING, true);
}

/// The settings of the node and whether it is switched on; the last of the devices.
fn node_of(r: &Rig) -> (NodeSettings, bool) {
    let d = r.app.config.devices.last().unwrap();
    let DeviceKind::Node(n) = &d.kind else { panic!("{d:?}") };
    (n.clone(), !d.disabled)
}

/// What the core was told of its ports: "+1" a port added, "-1" one ended.
fn ports(r: &Rig) -> Vec<String> {
    let of = |c: Command| match c {
        Command::AddPort { port, .. } => Some(format!("+{}", port.0)),
        Command::RemovePort { port } => Some(format!("-{}", port.0)),
        _ => None,
    };
    r.core.take_sent().into_iter().filter_map(of).collect()
}

fn state(r: &mut Rig, port: u32, status: paxcore::DeviceStatus) {
    r.core(CoreEvent::PortStatus { port: PortId(port), status, detail: String::new(), info: None });
}

/// The first time it is to run and needs a callsign; then it takes changes while it runs, and
/// switched off it keeps its settings. View › PaxNet Status follows.
#[test]
fn paxnet_is_switched_on_and_off() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093)]);
    let main = r.main;
    let view = |r: &mut Rig| r.root(main).find_item(main_win::NODE_VIEW_ITEM).unwrap().visible;
    // between the settings and the stations
    let items: Vec<String> = {
        let menu = r.root(main).find_item(main_win::TOOLS_MENU).unwrap();
        menu.submenu.iter().flatten().map(|i| i.name.clone()).collect()
    };
    let wanted = [main_win::SETTINGS_ITEM, main_win::NODE_SETTINGS_ITEM, main_win::STATIONS_ITEM];
    assert_eq!(items[..3], wanted);

    let w = open(&mut r);
    assert!(!r.h.is_modal(w));
    assert_eq!(open(&mut r), w);
    // it is off until the user switches it on, also with a callsign
    assert_eq!(crate::controls::checked(r.root(w), node::RUNNING), Some(false));
    set(&mut r, w, node::CALL, "db0abc");
    r.press(w, node::OK);
    assert_eq!((node_of(&r).0.call.as_str(), node_of(&r).1), ("DB0ABC", false));
    assert_eq!(ports(&r), Vec::<String>::new());
    assert!(!view(&mut r) && !r.app.config.runs_paxnet());
    r.app.config.devices.truncate(1);
    r.app.model.ports.devices.truncate(1);
    r.app.model.ports.next = PortId(1);
    let w = open(&mut r);
    crate::controls::set_checked(r.root(w), node::RUNNING, true);
    assert_eq!(caption(r.root(w), node::STATUS), "Deaktiviert");
    assert_eq!(r.root(w).find_list(node::PORTS).unwrap().rows.len(), 1);
    // no callsign: it says so and stays
    r.press(w, node::OK);
    let m = r.form(msg_box::FORM);
    let text = caption(r.root(m), msg_box::MESSAGE);
    assert_eq!(text, i18n::device::NODE_NO_CALL.text());
    r.close(m, DialogResult::Ok);
    assert_eq!(r.app.config.devices.len(), 1);
    set(&mut r, w, node::CALL, "db0abc");
    r.press(w, node::OK);
    assert!(r.h.find(node::FORM).is_none());
    assert_eq!((node_of(&r).0.call.as_str(), node_of(&r).1), ("DB0ABC", true));
    assert_eq!(ports(&r), ["+1"]);
    assert_eq!(r.app.model.ports.devices, [PortId(0), PortId(1)]);
    assert!(view(&mut r));

    // changed while it runs: the core gets the settings, its port stays
    state(&mut r, 1, paxcore::DeviceStatus::Ready);
    let w = open(&mut r);
    assert_eq!(caption(r.root(w), node::STATUS), "Bereit");
    state(&mut r, 1, paxcore::DeviceStatus::Init);
    assert_eq!(caption(r.root(w), node::STATUS), "Init");
    state(&mut r, 1, paxcore::DeviceStatus::Ready);
    set(&mut r, w, node::INFO, "Knoten");
    // the mailbox under an SSID the node does not have
    crate::controls::set_checked(r.root(w), node::MAILBOX_ON, true);
    set(&mut r, w, node::MAILBOX_SSID, "8");
    r.press(w, node::OK);
    let m = r.form(msg_box::FORM);
    let text = caption(r.root(m), msg_box::MESSAGE);
    assert_eq!(text, i18n::device::NODE_MAILBOX_SSID.text());
    r.close(m, DialogResult::Ok);
    set(&mut r, w, node::SSID_HIGH, "8");
    r.press(w, node::OK);
    let mailbox = node_of(&r).0.mailbox;
    assert!(mailbox.on && mailbox.ssid == Some(8));
    assert_eq!(ports(&r), ["+1"]);
    assert_eq!(node_of(&r).0.info, "Knoten");
    // nothing changed, and nothing taken over with Cancel
    let w = open(&mut r);
    r.press(w, node::OK);
    let w = open(&mut r);
    set(&mut r, w, node::CALL, "DB0XYZ");
    r.press(w, node::CANCEL);
    assert_eq!(ports(&r), Vec::<String>::new());
    assert_eq!(node_of(&r).0.call, "DB0ABC");

    let w = open(&mut r);
    crate::controls::set_checked(r.root(w), node::RUNNING, false);
    r.press(w, node::OK);
    assert_eq!(ports(&r), ["-1"]);
    assert_eq!((node_of(&r).0.info.as_str(), node_of(&r).1), ("Knoten", false));
    assert!(!view(&mut r));
    let w = open(&mut r);
    assert_eq!(crate::controls::checked(r.root(w), node::RUNNING), Some(false));
    assert_eq!(caption(r.root(w), node::STATUS), "Deaktiviert");
}

/// The other devices are left alone, also one that does not run as it should.
#[test]
fn paxnet_leaves_the_other_devices_alone() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094)]);
    state(&mut r, 0, paxcore::DeviceStatus::Error);
    let w = open(&mut r);
    switch_on(&mut r, w);
    r.press(w, node::OK);
    assert_eq!(ports(&r), ["+2"]);
}

/// The settings are open while PaxNet is set up: their devices do not show it, and applying them
/// keeps it. A channel renamed there is renamed in PaxNet's settings, in its open window too.
#[test]
fn paxnet_beside_the_open_settings() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094)]);
    let main = r.main;
    r.click(main, main_win::PORTS_ITEM);
    let s = r.form(settings::FORM);
    let rows = |r: &mut Rig, s| r.root(s).find_list(dev::DEVICE_LIST).unwrap().rows.len();
    // not a kind of device to add
    r.click(s, dev::ADD);
    let add = r.form(add_dev::FORM);
    let kinds = crate::controls::items(r.root(add), add_dev::KINDS);
    assert!(kinds.len() > 5 && !kinds.contains(&"PaxNet".to_string()), "{kinds:?}");
    r.close(add, DialogResult::Cancel);
    // renamed, not applied yet
    let rename = |r: &mut Rig, name: &str| {
        let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(0));
        r.click(s, dev::PROPERTIES);
        let d = r.form(axudp::FORM);
        crate::controls::set_text(r.root(d), axudp::NAME, name);
        r.press(d, axudp::OK);
    };
    rename(&mut r, "West");
    let w = open(&mut r);
    switch_on(&mut r, w);
    crate::controls::set_checked(r.root(w), node::USERS, false);
    r.event(w, AppEvent::Control(Event::Click(node::USERS.into())));
    r.press(w, node::OK);
    assert_eq!(node_of(&r).0.closed_ports, ["AXUDP10093 Nord"]);
    assert_eq!(rows(&mut r, s), 2);
    for port in 0..3 {
        state(&mut r, port, paxcore::DeviceStatus::Ready);
    }
    ports(&r);
    let beacon = |channel: &str| config::BeaconSettings {
        channel: channel.into(),
        text: "x".into(),
        ..config::BeaconSettings::default()
    };
    let of = |id, channel| paxcore::BeaconInfo {
        id,
        beacon: beacon(channel),
        next: Some(60),
        ..Default::default()
    };
    let beacons = vec![of(1, "AXUDP10094 Ost"), of(2, "AXUDP10093 Nord")];
    r.core(CoreEvent::Beacons { beacons });
    r.core.take_sent();
    r.press(s, settings::APPLY);
    assert_eq!(node_of(&r).0.closed_ports, ["AXUDP10093 West"]);
    // a beacon on it as well
    let commands = r.core.take_sent();
    let puts: Vec<_> = commands.iter().filter(|c| matches!(c, Command::PutBeacon { .. })).collect();
    assert_eq!(puts, [&Command::PutBeacon { id: 2, beacon: beacon("AXUDP10093 West") }]);
    for c in commands {
        paxcore::CoreLink::send(&r.core, c);
    }
    assert_eq!(r.app.config.devices.len(), 3);
    assert!(ports(&r).contains(&"+2".to_string()));

    // the open window follows, with what was entered in it
    let w = open(&mut r);
    set(&mut r, w, node::NEWS, "Neu");
    rename(&mut r, "Sued");
    r.press(s, settings::APPLY);
    let list = r.root(w).find_list(node::PORTS).unwrap();
    assert!(list.rows[0].cells[1].contains("Sued"), "{:?}", list.rows[0].cells);
    r.press(w, node::OK);
    let n = node_of(&r).0;
    assert_eq!((n.closed_ports, n.news.as_str()), (vec!["AXUDP10093 Sued".to_string()], "Neu"));

    // a device added comes before it, the last one removed leaves it
    r.click(s, dev::ADD);
    let add = r.form(add_dev::FORM);
    let i = crate::controls::items(r.root(add), add_dev::KINDS)
        .iter()
        .position(|k| k == "KISS seriell");
    crate::device_page::select_class(r.root(add), i.unwrap());
    r.close(add, DialogResult::Ok);
    r.press(r.form(crate::forms::tnc_device::id::FORM), crate::forms::tnc_device::id::OK);
    assert_eq!(rows(&mut r, s), 3);
    r.click(s, dev::DOWN);
    r.press(s, settings::APPLY);
    assert_eq!(r.app.config.devices.len(), 4);
    assert!(matches!(r.app.config.devices[2].kind, DeviceKind::Kiss(_)));
    node_of(&r);
    assert_eq!(r.app.model.ports.devices, [PortId(0), PortId(1), PortId(3), PortId(2)]);
    r.click(s, dev::REMOVE);
    r.close(r.form(msg_box::FORM), DialogResult::Yes);
    assert_eq!(rows(&mut r, s), 2);
    r.press(s, settings::OK);
    assert_eq!(r.app.config.devices.len(), 3);
    assert_eq!(node_of(&r).0.news, "Neu");
}

/// A core of before runs no node: the menu item is grey.
#[test]
fn paxnet_needs_a_core_that_knows_it() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, Vec::new());
    r.core(CoreEvent::Beacon { state: None });
    assert_eq!(r.action(main_win::NODE_SETTINGS, "Enabled"), Some(true));
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.core(CoreEvent::Beacon { state: None });
    assert_eq!(r.action(main_win::NODE_SETTINGS, "Enabled"), Some(false));
    r.menu(main_win::NODE_SETTINGS_ITEM);
    assert!(r.h.find(node::FORM).is_none());
}

fn number(r: &mut Rig, w: FormId, row: usize, number: &str) {
    widgets::lists::select_row(r.root(w).find_list_mut(node::PORTS).unwrap(), Some(row));
    r.event(w, AppEvent::Control(Event::Change(node::PORTS.into())));
    set(r, w, node::NUMBER, number);
    r.event(w, AppEvent::Control(Event::Change(node::NUMBER.into())));
}

/// The numbers of the ports: one twice is not taken; the lines that name a port follow a
/// change, and the numbers stay with their channels when devices change places or go.
#[test]
fn the_ports_of_paxnet_have_numbers() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094)]);
    let w = open(&mut r);
    switch_on(&mut r, w);
    set(&mut r, w, node::LINKS, "1 DB0XYZ");
    set(&mut r, w, node::CONVERS_LINKS, "1:DB0XYZ\nconvers.example.org");
    set(&mut r, w, node::COMMANDS, "M DB0XYZ-8\nDX 1:DB0XYZ-6");
    number(&mut r, w, 1, "0");
    r.press(w, node::OK);
    let m = r.form(msg_box::FORM);
    let text = i18n::tr!(i18n::device::NODE_PORT_NUMBER, 99);
    assert_eq!(caption(r.root(m), msg_box::MESSAGE), text);
    r.close(m, DialogResult::Ok);
    number(&mut r, w, 1, "12");
    r.press(w, node::OK);
    assert!(r.h.find(node::FORM).is_none());
    let n = node_of(&r).0;
    assert_eq!(n.port_numbers, ["0 AXUDP10093 Nord", "12 AXUDP10094 Ost"]);
    assert_eq!(n.links, ["12 DB0XYZ"]);
    assert_eq!(n.convers, ["12:DB0XYZ", "convers.example.org"]);
    assert_eq!(n.commands, ["M DB0XYZ-8", "DX 12:DB0XYZ-6"]);

    // the first device goes: the other keeps its number, a new one gets a free one
    let main = r.main;
    for port in 0..3 {
        state(&mut r, port, paxcore::DeviceStatus::Ready);
    }
    ports(&r);
    r.click(main, main_win::PORTS_ITEM);
    let s = r.form(settings::FORM);
    widgets::lists::select_row(r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap(), Some(0));
    r.click(s, dev::REMOVE);
    r.close(r.form(msg_box::FORM), DialogResult::Yes);
    r.press(s, settings::OK);
    let w = open(&mut r);
    let rows = &r.root(w).find_list(node::PORTS).unwrap().rows;
    assert_eq!(rows.iter().map(|r| r.cells[0].as_str()).collect::<Vec<_>>(), ["12"]);
}

/// Settings of before have no numbers: the ports keep those of their places, also when devices
/// change places; the core is told.
#[test]
fn the_ports_of_paxnet_keep_their_numbers() {
    let fonts = crate::resources::fonts();
    let n = NodeSettings { call: "DB0ABC".into(), ..Default::default() };
    let node_device = Device::new(DeviceKind::Node(n));
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094), node_device]);
    let main = r.main;
    for port in 0..3 {
        state(&mut r, port, paxcore::DeviceStatus::Ready);
    }
    r.click(main, main_win::PORTS_ITEM);
    let s = r.form(settings::FORM);
    widgets::lists::select_row(r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap(), Some(0));
    r.click(s, dev::DOWN);
    ports(&r);
    r.press(s, settings::OK);
    assert_eq!(ports(&r), ["+2"]);
    assert_eq!(node_of(&r).0.port_numbers, ["0 AXUDP10093 Nord", "1 AXUDP10094 Ost"]);
    assert_eq!(r.app.model.ports.devices, [PortId(1), PortId(0), PortId(2)]);
}

/// A channel for PaxNet alone is not offered for connects of the program, as long as PaxNet
/// runs and works on it.
#[test]
fn a_channel_for_paxnet_alone() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094)]);
    for (port, name) in [(0, "AXUDP Nord"), (1, "AXUDP Ost")] {
        let info = paxcore::PortInfo {
            name: name.into(),
            id: format!("AXUDP{}", 10093 + port),
            ready_text: String::new(),
            ..Default::default()
        };
        let status = paxcore::DeviceStatus::Ready;
        let port = PortId(port);
        r.core(CoreEvent::PortStatus { port, status, detail: String::new(), info: Some(info) });
    }
    let offered = |r: &Rig| -> Vec<String> {
        r.app.own_channels(r.app.radio_channels()).into_iter().map(|c| c.name).collect()
    };
    assert_eq!(offered(&r), ["AXUDP Nord", "AXUDP Ost"]);
    let w = open(&mut r);
    switch_on(&mut r, w);
    crate::controls::set_checked(r.root(w), node::ONLY, true);
    r.event(w, AppEvent::Control(Event::Click(node::ONLY.into())));
    r.press(w, node::OK);
    assert_eq!(node_of(&r).0.only_ports, ["AXUDP10093 Nord"]);
    assert_eq!(offered(&r), ["AXUDP Ost"]);
    // the monitor has it still
    assert_eq!(r.app.radio_channels().len(), 2);
    r.app.config.devices[2].disabled = true;
    assert_eq!(offered(&r).len(), 2);
}

/// The window opens as large as it was; its texts share the height.
#[test]
fn the_window_keeps_its_size() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093)]);
    let w = open(&mut r);
    let rect = |r: &mut Rig, w, name: &str| r.root(w).find(name).unwrap().rect;
    let (greeting, help) = (rect(&mut r, w, node::GREETING), rect(&mut r, w, node::HELP));
    let blocked = rect(&mut r, w, node::BLOCKED);
    r.root(w).set_outer_size(767, 882, &fonts);
    r.press(w, node::CANCEL);
    let kept = r.app.config.run.windows.node_device;
    assert_eq!((kept.width, kept.height), (Some(767), Some(882)));

    let w = open(&mut r);
    let now = rect(&mut r, w, node::GREETING);
    assert_eq!((now.y, now.w, now.h), (greeting.y, greeting.w + 200, greeting.h + 100));
    let now = rect(&mut r, w, node::HELP);
    assert_eq!((now.y, now.h), (help.y + 300, help.h + 100));
    assert_eq!(rect(&mut r, w, node::BLOCKED).h, blocked.h + 400);
    // not smaller than its controls need
    r.press(w, node::CANCEL);
    r.app.config.run.windows.node_device.height = Some(100);
    let w = open(&mut r);
    assert_eq!(rect(&mut r, w, node::HELP).h, help.h);
}

/// The pages as large as the window opens first and larger, into the folder `PAXON_TEST_PNG`.
#[test]
fn the_settings_drawn() {
    let Some(dir) = std::env::var_os("PAXON_TEST_PNG") else { return };
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts, vec![axudp("Nord", 10093), axudp("Ost", 10094)]);
    let w = open(&mut r);
    let pages = [
        node::NODE_PAGE,
        node::CHANNELS_PAGE,
        node::LINKS_PAGE,
        node::NET_PAGE,
        node::CONVERS_PAGE,
        node::MAILBOX_PAGE,
        node::TEXTS_PAGE,
        node::COMMANDS_PAGE,
        node::BLOCKED_PAGE,
    ];
    for (size, large, scale) in
        [((567, 482), "", 1), ((900, 700), "large-", 1), ((900, 700), "large-", 2)]
    {
        r.root(w).set_outer_size(size.0, size.1, &fonts);
        for page in pages {
            let root = r.root(w);
            root.find_mut(node::PAGES).unwrap().set_active_page(page);
            root.layout(&fonts);
            let bmp = root.render_as(fonts.at(scale), false);
            bmp.save_png(
                std::path::Path::new(&dir).join(format!("node_device-{large}{page}-{scale}.png")),
            )
            .unwrap();
        }
    }
}
