use super::*;

use crate::forms::ping::id as ping;
use paxcore::{ConnectError, HeardStation, PortInfo, RadioId, RadioPort, RequestId};
use widgets::lists;

fn port(r: &mut Rig, no: u32, name: &str) {
    r.core(CoreEvent::PortStatus {
        port: PortId(no),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(PortInfo { name: name.into(), id: name.into(), ..Default::default() }),
    });
}

/// The program with two frame ports and a hostmode TNC.
fn rig(fonts: &Fonts) -> Rig<'_> {
    let my_calls = vec![config::MyCall { call: "DL1ABC".into(), ..Default::default() }];
    let mut c = config::Config { my_calls, ..Default::default() };
    c.run.history.stations = vec![
        config::MruStation { call: "DB0ABC".into(), port: "AXUDP".into() },
        config::MruStation { call: "DB0XYZ".into(), port: "SM".into() },
    ];
    let mut r = Rig::with(fonts, c, None);
    port(&mut r, 0, "SM");
    port(&mut r, 1, "AXUDP");
    r.app.model.ports.link.insert(PortId(2));
    let ports = vec![RadioPort { name: "TNC3".into(), handle: RadioId::Port(0), id: "HM".into() }];
    r.core(CoreEvent::RadioPorts {
        port: PortId(2),
        device_name: "TNC3".into(),
        version: String::new(),
        ports,
        pings: false,
        views: false,
    });
    r.core.take_sent();
    r
}

/// The ping sent since the last time: its request, port and path.
fn sent(r: &Rig) -> Option<(RequestId, PortId, String)> {
    let pings = r.core.take_sent().into_iter().filter_map(|c| match c {
        Command::Ping { request, port, my_call, path } => {
            assert_eq!(my_call, "DL1ABC");
            Some((request, port, path))
        }
        _ => None,
    });
    let pings: Vec<_> = pings.collect();
    assert!(pings.len() <= 1, "one at a time");
    pings.into_iter().next()
}

fn told(r: &mut Rig, request: RequestId, ms: Option<u32>, error: Option<ConnectError>) {
    r.core(CoreEvent::PingResult { request, ms, error });
}

fn rows(r: &mut Rig, w: FormId) -> Vec<String> {
    let lv = r.root(w).find_list(ping::RESULTS).unwrap();
    lv.rows.iter().map(|row| row.cells[1].clone()).collect()
}

/// The program with an extension besides the frame ports.
fn rig_with_addon(fonts: &Fonts, pings: bool) -> Rig<'_> {
    let mut r = rig(fonts);
    r.app.config.devices = vec![config::Device::new(config::DeviceKind::Addon(Default::default()))];
    r.app.model.ports.devices = vec![PortId(3)];
    r.app.model.ports.link.insert(PortId(3));
    let id = RadioId::Only;
    let ports = vec![RadioPort { name: "Example".into(), handle: id, id: "EXAMPLE:".into() }];
    r.core(CoreEvent::RadioPorts {
        port: PortId(3),
        device_name: "Example".into(),
        version: String::new(),
        ports,
        pings,
        views: true,
    });
    r.core.take_sent();
    r
}

/// An extension may have pings of its own; other devices with layer 2 have none.
#[test]
fn pings_with_an_extension() {
    let fonts = crate::resources::fonts();
    let mut r = rig_with_addon(&fonts, false);
    r.menu(main_win::PING_ITEM);
    let w = r.form(ping::FORM);
    assert_eq!(crate::controls::items(r.root(w), ping::CHANNEL).len(), 2);
    let mut r = rig_with_addon(&fonts, true);
    r.menu(main_win::PING_ITEM);
    let w = r.form(ping::FORM);
    let channels = crate::controls::items(r.root(w), ping::CHANNEL);
    assert_eq!(channels.len(), 3, "{channels:?}");
    crate::controls::set_selected(r.root(w), ping::CHANNEL, Some(2));
    r.click(w, ping::START);
    let (_, port, path) = sent(&r).expect("a ping");
    assert_eq!((port, path.as_str()), (PortId(3), "DB0ABC"));
}

#[test]
fn a_series_of_pings() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts);
    r.menu(main_win::PING_ITEM);
    let w = r.form(ping::FORM);
    assert!(!r.h.is_modal(w));
    // the frame ports only, that of the last connect first
    assert_eq!(crate::controls::items(r.root(w), ping::CHANNEL), ["SM", "AXUDP"]);
    assert_eq!(crate::controls::selected(r.root(w), ping::CHANNEL), Some(1));
    r.click(w, ping::START);
    // five, each after the answer to the one before
    for (i, ms) in [Some(900), None, Some(700), Some(1100)].into_iter().enumerate() {
        let (request, port, path) = sent(&r).expect("a frame");
        assert_eq!((port, path.as_str()), (PortId(1), "DB0ABC"));
        assert_eq!((rows(&mut r, w).len(), caption(r.root(w), ping::SUMMARY)), (i + 1, "".into()));
        told(&mut r, request, ms, None);
        // the same answer twice counts once
        told(&mut r, request, ms, None);
    }
    let (request, ..) = sent(&r).unwrap();
    told(&mut r, request, Some(1300), None);
    assert_eq!(sent(&r), None);
    assert_eq!(rows(&mut r, w), ["900 ms", "keine Antwort", "700 ms", "1100 ms", "1300 ms"]);
    let summary = caption(r.root(w), ping::SUMMARY);
    assert_eq!(
        summary,
        "5 gesendet, 4 beantwortet. Laufzeit in ms: kürzeste 700, mittlere 1000, längste 1300"
    );

    // stopped: what comes then does not count
    r.click(w, ping::START);
    let (request, ..) = sent(&r).unwrap();
    told(&mut r, request, None, None);
    let (request, ..) = sent(&r).unwrap();
    r.click(w, ping::START);
    told(&mut r, request, Some(500), None);
    assert_eq!((sent(&r), rows(&mut r, w)), (None, vec!["keine Antwort".to_string()]));
    assert!(caption(r.root(w), ping::SUMMARY).starts_with("Keine Antwort."));

    // an error ends it, and so does a lost connection to the core
    r.click(w, ping::START);
    let (request, ..) = sent(&r).unwrap();
    told(&mut r, request, None, Some(ConnectError::DeviceError));
    assert_eq!((sent(&r), rows(&mut r, w).len()), (None, 0));
    assert_eq!(caption(r.root(w), ping::SUMMARY), "Gerätefehler.");

    // no call: a beep
    crate::controls::set_text(r.root(w), ping::CALL, "DB0-ABC");
    let beeps = r.calls.borrow().beeps;
    r.click(w, ping::START);
    assert_eq!((sent(&r), r.calls.borrow().beeps), (None, beeps + 1));

    // a new port joins the list, the one chosen stays
    port(&mut r, 3, "KISS");
    assert_eq!(crate::controls::items(r.root(w), ping::CHANNEL), ["SM", "AXUDP", "KISS"]);
    assert_eq!(crate::controls::selected(r.root(w), ping::CHANNEL), Some(1));
}

/// The menu of a station heard, and a core that knows no pings.
#[test]
fn a_station_heard_is_pinged() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts);
    let main = r.main;
    r.click(main, &button_name(0));
    r.core(CoreEvent::Heard {
        request: RequestId::default(),
        revision: 1,
        stations: Some(vec![HeardStation {
            call: "DB0DEF".into(),
            port: PortId(0),
            radio: 0,
            ago: 0,
            via: vec!["DB0AAA".into(), "DB0BBB".into()],
            frames: 1,
            signal: None,
        }]),
    });
    r.menu(main_win::PING_ITEM);
    let w = r.form(ping::FORM);
    let call = |r: &mut Rig| r.root(w).find(ping::CALL).unwrap().text().to_string();
    assert_eq!(call(&mut r), "DB0ABC", "none selected");
    lists::select_row(r.root(main).find_list_mut(main_win::HEARD).unwrap(), Some(0));
    r.event(main, AppEvent::Control(Event::ContextPopup(main_win::HEARD.into())));
    r.click(main, main_win::PING);
    assert_eq!(r.form(ping::FORM), w, "the same window");
    assert_eq!(call(&mut r), "DB0DEF DB0BBB DB0AAA");
    assert_eq!(crate::controls::selected(r.root(w), ping::CHANNEL), Some(0));
    r.click(main, main_win::HEARD_CONNECT);
    let d = r.form(connect::FORM);
    assert_eq!(r.root(d).find(connect::CALL).unwrap().text(), "DB0DEF DB0BBB DB0AAA");
    r.close(d, DialogResult::Cancel);

    let item = |r: &mut Rig| r.root(main).find_item(main_win::PING_ITEM).unwrap().visible;
    assert!(item(&mut r));
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.event(main, AppEvent::Wake);
    r.click(main, &button_name(1));
    assert!(!item(&mut r) && r.h.find(ping::FORM).is_none());
}
