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
/// switched off it keeps its settings. View › PaxNet follows.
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
    assert_eq!(crate::controls::checked(r.root(w), node::RUNNING), Some(true));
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
    r.press(w, node::OK);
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
    set(&mut r, w, node::CALL, "DB0ABC");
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
    set(&mut r, w, node::CALL, "DB0ABC");
    crate::controls::set_checked(r.root(w), node::USERS, false);
    r.event(w, AppEvent::Control(Event::Click(node::USERS.into())));
    r.press(w, node::OK);
    assert_eq!(node_of(&r).0.closed_ports, ["AXUDP10093 Nord"]);
    assert_eq!(rows(&mut r, s), 2);
    for port in 0..3 {
        state(&mut r, port, paxcore::DeviceStatus::Ready);
    }
    ports(&r);
    r.press(s, settings::APPLY);
    assert_eq!(node_of(&r).0.closed_ports, ["AXUDP10093 West"]);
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
    let i = crate::controls::items(r.root(add), add_dev::KINDS).iter().position(|k| k == "KISS");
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
