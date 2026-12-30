use super::*;

use crate::forms::node_view::id as node;
use paxcore::{
    NodeDestination, NodeLinkState as Link, NodeNeighbour, NodeNet, NodeState, NodeVisitor,
    RequestId,
};
use widgets::lists;

/// A program with a KISS TNC and PaxNet.
fn config_with_node() -> config::Config {
    let mut c = config::Config::default();
    let settings = config::NodeSettings { call: "DB0ABC".into(), ..Default::default() };
    c.devices = vec![
        config::Device::new(config::DeviceKind::Kiss(config::TncSettings {
            port: "COM3".into(),
            ..Default::default()
        })),
        config::Device::new(config::DeviceKind::Node(settings)),
    ];
    c
}

fn neighbour(call: &str, net: NodeNet, state: Link) -> NodeNeighbour {
    NodeNeighbour { port: 0, call: call.into(), net, state, ..Default::default() }
}

/// Neighbours of every kind, `destinations` destinations and two visitors.
fn sample(destinations: u32) -> NodeState {
    let destination = |i: u32| {
        let letters = [i / 676 % 26, i / 26 % 26, i % 26].map(|n| (b'A' + n as u8) as char);
        let net = [NodeNet::FlexNet, NodeNet::NetRom, NodeNet::Inp3][i as usize % 3];
        let call = format!("DB{}{}", i / 17576 % 10, String::from_iter(letters));
        NodeDestination {
            call: if i.is_multiple_of(4) { format!("{call}-{}", i % 9 + 1) } else { call },
            high: if i.is_multiple_of(5) { 15 } else { 0 },
            alias: if net == NodeNet::FlexNet { String::new() } else { format!("N{i:05}") },
            net,
            cost: if net == NodeNet::NetRom { i % 256 } else { i * 7 % 2990 + 2 },
            via: ["DB0XYZ", "DB0NET", "DB0INP-2"][i as usize % 3].into(),
        }
    };
    NodeState {
        call: "DB0ABC".into(),
        mailbox: Some(paxcore::NodeMailbox { messages: 31, unread: 4, bytes: 70_000 }),
        uptime: 3600,
        neighbours: vec![
            NodeNeighbour {
                own: Some(12),
                other: Some(14),
                cost: Some(13),
                destinations: destinations / 3,
                ..neighbour("DB0XYZ", NodeNet::FlexNet, Link::Up)
            },
            NodeNeighbour {
                cost: Some(192),
                destinations: destinations / 3,
                ..neighbour("DB0NET", NodeNet::NetRom, Link::Up)
            },
            NodeNeighbour { own: Some(120), ..neighbour("DB0INP-2", NodeNet::Inp3, Link::Waiting) },
            neighbour("DB0FAR-10", NodeNet::FlexNet, Link::Connecting),
            neighbour("DB0OLD", NodeNet::FlexNet, Link::Down),
            neighbour("DB0BOX-8", NodeNet::Local, Link::Down),
        ],
        destinations: (0..destinations).map(destination).collect(),
        visitors: vec![
            NodeVisitor {
                radio: None,
                link: 5,
                port: Some(0),
                call: "DG1FAZ-1".into(),
                since: 754,
                to: String::new(),
                up: true,
            },
            NodeVisitor {
                radio: None,
                link: 9,
                port: None,
                call: "DL1ABC".into(),
                since: 12,
                to: "DB0FAR-8".into(),
                up: false,
            },
        ],
    }
}

/// The questions and orders for the node sent since the last time.
fn sent(r: &Rig) -> (Vec<RequestId>, Vec<Command>) {
    let (mut asked, mut orders) = (Vec::new(), Vec::new());
    for c in r.core.take_sent() {
        match c {
            Command::NodeState { request } => asked.push(request),
            Command::NodeDisconnect { .. } | Command::NodeReconnect { .. } => orders.push(c),
            _ => {}
        }
    }
    (asked, orders)
}

fn cells(r: &mut Rig, w: FormId, list: &str, column: usize) -> Vec<String> {
    let rows = &r.root(w).find_list(list).unwrap().rows;
    rows.iter().map(|row| row.cells[column].clone()).collect()
}

fn select(r: &mut Rig, w: FormId, list: &str, row: usize) {
    lists::select_row(r.root(w).find_list_mut(list).unwrap(), Some(row));
    r.event(w, AppEvent::Control(Event::Change(list.into())));
}

fn shows_item(r: &mut Rig) -> bool {
    let main = r.main;
    r.root(main).find_item(main_win::NODE_VIEW_ITEM).unwrap().visible
}

fn tnc_reports(r: &mut Rig) {
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: "KISS COM3".into(),
            id: "KISSCOM3".into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    });
}

/// View › PaxNet Status: what the node knows as lists; the core is asked again after its answer, and
/// what is selected stays so.
#[test]
fn the_window_of_the_node() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::with(&fonts, config_with_node(), None);
    tnc_reports(&mut r);
    assert!(shows_item(&mut r));
    r.core.take_sent();
    r.menu(main_win::NODE_VIEW_ITEM);
    let w = r.form(node::FORM);
    assert!(!r.h.is_modal(w));
    assert_eq!(r.action(main_win::NODE_VIEW, "Checked"), Some(true));
    let (asked, _) = sent(&r);
    assert_eq!(asked.len(), 1);
    // not again before the answer, and none but the answer counts
    r.core(CoreEvent::NodeState { request: RequestId(9999), state: Box::new(sample(9)) });
    assert_eq!(cells(&mut r, w, node::NEIGHBOURS, 0), Vec::<String>::new());
    assert!(sent(&r).0.is_empty());
    r.core(CoreEvent::NodeState { request: asked[0], state: Box::new(sample(30)) });
    assert!(sent(&r).0.is_empty());
    let status = caption(r.root(w), node::STATUS);
    assert!(status.starts_with("DB0ABC läuft seit "), "{status}");
    assert!(status.ends_with("; Mailbox: 31 Nachrichten, 4 ungelesen, 69 kB"), "{status}");
    let calls = ["DB0XYZ", "DB0NET", "DB0INP-2", "DB0FAR-10", "DB0OLD", "DB0BOX-8"];
    assert_eq!(cells(&mut r, w, node::NEIGHBOURS, 0), calls);
    assert_eq!(cells(&mut r, w, node::NEIGHBOURS, 1), ["KISS COM3"; 6]);
    assert_eq!(cells(&mut r, w, node::NEIGHBOURS, 4)[..3], ["12 / 14", "", "120 / -"]);
    assert_eq!(cells(&mut r, w, node::NEIGHBOURS, 5)[..3], ["13", "Q 192", ""]);
    assert_eq!(cells(&mut r, w, node::VISITORS, 2), ["", "DB0FAR-8"]);
    assert_eq!(cells(&mut r, w, node::VISITORS, 4), ["am Prompt", "Aufbau"]);

    // a neighbour's link set up anew; a station entered has none
    let enabled = |r: &mut Rig, name: &str| r.root(w).find(name).unwrap().enabled;
    assert!(!enabled(&mut r, node::RECONNECT) && !enabled(&mut r, node::DISCONNECT));
    select(&mut r, w, node::NEIGHBOURS, 5);
    assert!(!enabled(&mut r, node::RECONNECT));
    select(&mut r, w, node::NEIGHBOURS, 4);
    assert!(enabled(&mut r, node::RECONNECT));
    r.press(w, node::RECONNECT);
    let (asked, orders) = sent(&r);
    assert_eq!(orders, [Command::NodeReconnect { port: 0, call: "DB0OLD".into() }]);
    // ... asked at once what became of it; the neighbour stays selected where it is now
    assert_eq!(asked.len(), 1);
    let mut next = sample(30);
    next.neighbours.remove(0);
    r.core(CoreEvent::NodeState { request: asked[0], state: Box::new(next) });
    assert_eq!(lists::selected_row(r.root(w).find_list(node::NEIGHBOURS).unwrap()), Some(3));

    // a connection ended, by the menu of the list
    select(&mut r, w, node::VISITORS, 1);
    r.event(w, AppEvent::Control(Event::ContextPopup(node::VISITORS.into())));
    r.click(w, node::DISCONNECT);
    assert_eq!(sent(&r).1, [Command::NodeDisconnect { link: 9 }]);

    // a click on a header sorts, another one the other way round
    let sort = |r: &mut Rig, list: &str, column| {
        r.event(w, AppEvent::Control(Event::ColumnClick(list.into(), column)));
        cells(r, w, list, 0)
    };
    let sorted = ["DB0BOX-8", "DB0FAR-10", "DB0INP-2", "DB0NET", "DB0OLD"];
    assert_eq!(sort(&mut r, node::NEIGHBOURS, 0), sorted);
    assert_eq!(sort(&mut r, node::NEIGHBOURS, 0)[0], "DB0OLD");
    select(&mut r, w, node::NEIGHBOURS, 0);
    r.press(w, node::RECONNECT);
    let order = Command::NodeReconnect { port: 0, call: "DB0OLD".into() };
    assert_eq!(sent(&r).1, [order]);

    // destinations looked for
    assert_eq!(caption(r.root(w), node::COUNT), "30 Ziele");
    crate::controls::set_text(r.root(w), node::SEARCH, "db0aab");
    r.event(w, AppEvent::Control(Event::Change(node::SEARCH.into())));
    assert_eq!(cells(&mut r, w, node::DESTINATIONS, 0), ["DB0AAB"]);
    assert_eq!(caption(r.root(w), node::COUNT), "1 von 30 Zielen");

    r.menu(main_win::NODE_VIEW_ITEM);
    assert!(r.h.find(node::FORM).is_none() && r.app.ui.node_view.is_none());
    assert_eq!(r.action(main_win::NODE_VIEW, "Checked"), Some(false));

    // the button in the command bar opens the settings, not this window
    r.menu(main_win::NODE_SETTINGS_BUTTON);
    assert!(r.h.find(crate::forms::node_device::id::FORM).is_some());
    assert!(r.h.find(node::FORM).is_none());
}

/// Without a node among the devices there is no window: the menu does not offer it, and an
/// open one closes when the node goes. An older core has none.
#[test]
fn the_window_needs_a_node() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::Beacon { state: None });
    assert!(!shows_item(&mut r));
    r.menu(main_win::NODE_VIEW_ITEM);
    assert!(r.h.find(node::FORM).is_none());

    let mut r = Rig::with(&fonts, config_with_node(), None);
    r.menu(main_win::NODE_VIEW_ITEM);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    r.form(node::FORM);
    r.app.config.devices[1].disabled = true;
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(node::FORM).is_none());
}

/// Thousands of destinations: a row selected and the place in the list stay with the next
/// answer, which takes no longer than a frame or two.
#[test]
fn the_window_with_thousands_of_destinations() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::with(&fonts, config_with_node(), None);
    tnc_reports(&mut r);
    r.core.take_sent();
    r.menu(main_win::NODE_VIEW_ITEM);
    let w = r.form(node::FORM);
    let request = sent(&r).0[0];
    r.core(CoreEvent::NodeState { request, state: Box::new(sample(10_000)) });
    r.event(w, AppEvent::Control(Event::ColumnClick(node::DESTINATIONS.into(), 3)));
    let first = cells(&mut r, w, node::DESTINATIONS, 3);
    assert_eq!((first.len(), first[0].as_str(), first[9999].as_str()), (10_000, "2", "Q 0"));
    let lv = r.root(w).find_list_mut(node::DESTINATIONS).unwrap();
    lists::select_row(lv, Some(5003));
    lv.top = 5000;
    let at = |r: &mut Rig| {
        let lv = r.root(w).find_list(node::DESTINATIONS).unwrap();
        let selected = lists::selected_row(lv).unwrap();
        (lv.rows[selected].cells.clone(), selected - lv.top)
    };
    let before = at(&mut r);
    let mut next = sample(10_000);
    next.destinations.drain(..100);
    r.app.node_view_lost();
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let request = sent(&r).0[0];
    let begin = portable::time::Instant::now();
    r.core(CoreEvent::NodeState { request, state: Box::new(next) });
    println!("10000 destinations: {:?}", begin.elapsed());
    assert_eq!(at(&mut r), before);
}

/// The pages full, in three languages at 100 and 200 %, to look at (`PAXON_TEST_PNG`).
#[test]
fn the_window_drawn() {
    let Some(dir) = std::env::var_os("PAXON_TEST_PNG") else { return };
    let fonts = crate::resources::fonts();
    for lang in [i18n::Language::German, i18n::Language::English, i18n::Language::French] {
        i18n::isolate_thread();
        i18n::set_language(lang);
        let mut r = Rig::with(&fonts, config_with_node(), None);
        tnc_reports(&mut r);
        r.core.take_sent();
        r.menu(main_win::NODE_VIEW_ITEM);
        let w = r.form(node::FORM);
        let request = sent(&r).0[0];
        r.core(CoreEvent::NodeState { request, state: Box::new(sample(2345)) });
        r.event(w, AppEvent::Control(Event::ColumnClick(node::DESTINATIONS.into(), 0)));
        select(&mut r, w, node::NEIGHBOURS, 1);
        for page in [node::NEIGHBOURS_PAGE, node::DESTINATIONS_PAGE, node::VISITORS_PAGE] {
            let root = r.root(w);
            if let Some(Kind::Tabs(t)) = root.find_mut(node::PAGES).map(|c| &mut c.kind) {
                t.active_page = page.into();
            }
            root.layout(&fonts);
            for scale in [1, 2] {
                let name = format!("node_view-{page}-{}-{scale}.png", lang.code());
                let bmp = root.render_as(fonts.at(scale), false);
                bmp.save_png(Path::new(&dir).join(name)).unwrap();
            }
        }
    }
}

/// A column dragged to another place with the mouse is there again when the window opens the next
/// time, also after a new start of the program.
#[test]
fn moved_columns_stay_where_they_are() {
    i18n::isolate_thread();
    let fonts = crate::resources::fonts();
    let mut r = Rig::with(&fonts, config_with_node(), None);
    tnc_reports(&mut r);
    let order = |r: &mut Rig, list: &str| {
        let w = r.form(node::FORM);
        r.root(w).find_list(list).unwrap().order.clone()
    };
    r.menu(main_win::NODE_VIEW_ITEM);
    let w = r.form(node::FORM);
    let request = sent(&r).0[0];
    r.core(CoreEvent::NodeState { request, state: Box::new(sample(30)) });
    assert!(order(&mut r, node::NEIGHBOURS).is_empty());

    // the second column in front of the first
    let root = r.root(w);
    root.layout(&fonts);
    let mut ia = widgets::interact::Interaction::new(root);
    let (mut x0, mut y) = (0, 0);
    let mut path = Some(&*root);
    // (where the list is in the window)
    while let Some(c) = path {
        (x0, y) = (x0 + c.rect.x, y + c.rect.y);
        path = c.children.iter().find(|c| c.find(node::NEIGHBOURS).is_some());
    }
    (x0, y) = (x0 - root.rect.x, y - root.rect.y + 10);
    let first = widgets::lists::columns(match &root.find(node::NEIGHBOURS).unwrap().kind {
        Kind::ListView(lv) => lv,
        _ => unreachable!(),
    })[0]
        .1;
    let (button, mods) = (widgets::input::MouseButton::Left, Mods::default());
    ia.mouse_down(root, &fonts, x0 + first + 20, y, button, mods);
    ia.mouse_move(root, &fonts, x0 + 15, y);
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        for (dark, name) in [(false, "columns.png"), (true, "columns-dark.png")] {
            root.render_as(fonts.at(2), dark).save_png(Path::new(&dir).join(name)).unwrap();
        }
    }
    let events = ia.mouse_up(root, &fonts, x0 + 15, y, button, mods);
    assert!(events.contains(&Event::ColumnsMoved(node::NEIGHBOURS.into())), "{events:?}");
    for e in events {
        r.event(w, AppEvent::Control(e));
    }
    let moved = order(&mut r, node::NEIGHBOURS);
    assert_eq!(moved[..3], [1, 0, 2]);

    // closed and opened again: only this list
    r.menu(main_win::NODE_VIEW_ITEM);
    r.menu(main_win::NODE_VIEW_ITEM);
    assert_eq!(order(&mut r, node::NEIGHBOURS), moved);
    assert!(order(&mut r, node::DESTINATIONS).is_empty());

    // from the file of the window's state
    let text = r.app.config.to_toml().unwrap();
    let config = config::Config::from_toml(&text).unwrap();
    assert_eq!(config.run.windows.columns.len(), 1);
    let mut r = Rig::with(&fonts, config, None);
    tnc_reports(&mut r);
    r.menu(main_win::NODE_VIEW_ITEM);
    assert_eq!(order(&mut r, node::NEIGHBOURS), moved);

    // back as declared: nothing is kept
    let w = r.form(node::FORM);
    r.root(w).find_list_mut(node::NEIGHBOURS).unwrap().order.sort_unstable();
    r.event(w, AppEvent::Control(Event::ColumnsMoved(node::NEIGHBOURS.into())));
    assert!(r.app.config.run.windows.columns.is_empty());
}
