//! The devices' symbol in the menu bar and the device page of the settings: their states, the
//! calibration and the order of the devices.

use super::*;
use widgets::status_mark::Tone;

/// Opens the settings with the devices' symbol.
fn device_page(r: &mut Rig) -> FormId {
    let main = r.main;
    r.click(main, main_win::PORTS_ITEM);
    r.form(settings::FORM)
}

/// The symbol is there without devices as well; a click opens the settings on the devices'
/// page, also when they are open on another one.
#[test]
fn the_devices_symbol_opens_the_device_page() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let symbol = |r: &mut Rig| {
        let item = r.root(main).find_item(main_win::PORTS_ITEM).unwrap();
        (item.visible, item.mark.unwrap().tone, item.hint.clone())
    };
    assert_eq!(symbol(&mut r), (true, Tone::None, "Kein Gerät ist aktiv".to_string()));
    let page = |r: &mut Rig, s| {
        let pages = r.root(s).find(settings::PAGES).unwrap();
        pages.active_page_name().to_string()
    };
    let s = device_page(&mut r);
    assert_eq!(page(&mut r, s), settings::DEVICES_PAGE);
    r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(settings::TEXTS_PAGE);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    assert_eq!(device_page(&mut r), s);
    assert_eq!(page(&mut r, s), settings::DEVICES_PAGE);
    // with a device its state
    let status = |status| CoreEvent::PortStatus {
        port: paxcore::PortId(0),
        status,
        detail: String::new(),
        info: None,
    };
    r.core(status(paxcore::DeviceStatus::Ready));
    assert_eq!(symbol(&mut r).1, Tone::Good);
    r.core(status(paxcore::DeviceStatus::Error));
    assert_eq!(symbol(&mut r).1, Tone::Bad);
    // the settings opened as usual start with their first page
    r.press(s, settings::CANCEL);
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert_eq!(page(&mut r, s), settings::GENERAL_PAGE);
}

/// The button calibrates a 6PACK or SRP TNC or a PR430 that runs and stops it again; it is grey
/// for the other devices.
#[test]
fn the_device_page_calibrates_a_sixpack_tnc() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = |port: &str| config::TncSettings { port: port.into(), ..Default::default() };
    config.devices = vec![
        config::Device::new(config::DeviceKind::Kiss(tnc("COM98"))),
        config::Device::new(config::DeviceKind::Sixpack(tnc("COM99"))),
        config::Device::new(config::DeviceKind::Pr430(config::Pr430Settings {
            port: "COM97".into(),
            ..Default::default()
        })),
        config::Device::new(config::DeviceKind::Sixpack(tnc("COM96"))),
        config::Device::new(config::DeviceKind::Srp(tnc("COM95"))),
    ];
    config.devices[3].disabled = true;
    let mut r = Rig::with(&fonts, config, None);
    let s = device_page(&mut r);
    let button = |r: &mut Rig| r.root(s).find(dev::CALIBRATE).unwrap().caption().to_string();
    let select = |r: &mut Rig, row: usize| {
        let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(row));
        r.event(s, AppEvent::Control(Event::Change(dev::DEVICE_LIST.into())));
        assert_eq!(button(r), i18n::form::devices::CALIBRATE.text());
        r.root(s).find(dev::CALIBRATE).unwrap().enabled
    };
    assert!(!select(&mut r, 0));
    assert!(select(&mut r, 2));
    assert!(select(&mut r, 4));
    assert!(!select(&mut r, 3), "disabled");
    assert!(select(&mut r, 1));
    r.core.take_sent();
    let stop = i18n::form::devices::CALIBRATE_STOP.text();
    r.click(s, dev::CALIBRATE);
    assert_eq!(button(&mut r), stop);
    // another device does not calibrate, this one still does
    assert!(select(&mut r, 2));
    widgets::lists::select_row(r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap(), Some(1));
    r.event(s, AppEvent::Control(Event::Change(dev::DEVICE_LIST.into())));
    assert_eq!(button(&mut r), stop);
    r.click(s, dev::CALIBRATE);
    assert_eq!(button(&mut r), i18n::form::devices::CALIBRATE.text());
    // over by itself after its time
    r.click(s, dev::CALIBRATE);
    r.event(r.main, AppEvent::Wake);
    assert_eq!(button(&mut r), stop);
    for until in r.app.model.ports.calibrations.values_mut() {
        *until = portable::time::Instant::now();
    }
    r.event(r.main, AppEvent::Wake);
    assert_eq!(button(&mut r), i18n::form::devices::CALIBRATE.text());
    let sent: Vec<(u32, u32)> = r
        .core
        .take_sent()
        .iter()
        .filter_map(|c| match c {
            Command::Calibrate { port, minutes } => Some((port.0, *minutes)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [(1, 1), (1, 0), (1, 1)]);
}

/// The port of another Paxon calibrates as the device there does, while it works.
#[test]
fn the_device_page_calibrates_the_port_of_another_paxon() {
    use paxcore::{Calibration, DeviceStatus, TestSignal};
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.set_experiment(config::Experiment::LendPorts, true);
    let borrowed = config::PaxonSettings::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Paxon(borrowed))];
    let mut r = Rig::with(&fonts, config, None);
    let s = device_page(&mut r);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.event(s, AppEvent::Control(Event::Change(dev::DEVICE_LIST.into())));
    // whether the button works then, and what its menu has
    let told = |r: &mut Rig, status, calibration: Calibration| {
        let info = Some(paxcore::PortInfo { calibration, ..Default::default() });
        r.core(CoreEvent::PortStatus { port: PortId(0), status, detail: String::new(), info });
        let button = r.root(s).find(dev::CALIBRATE).unwrap();
        let shown = button.menus[0].items.iter().filter(|i| i.visible);
        (button.enabled, shown.map(|i| i.name.clone()).collect::<Vec<_>>())
    };
    let tnc = Calibration { tnc: true, ..Default::default() };
    let modem =
        Calibration { signals: vec![TestSignal::Mark, TestSignal::Space], ..Default::default() };
    assert_eq!(told(&mut r, DeviceStatus::Ready, Calibration::default()), (false, vec![]));
    let menu = vec![dev::TEST_MARK.to_string(), dev::TEST_SPACE.to_string()];
    assert_eq!(told(&mut r, DeviceStatus::Ready, modem), (true, menu));
    assert_eq!(told(&mut r, DeviceStatus::Error, tnc.clone()), (false, vec![]));
    assert_eq!(told(&mut r, DeviceStatus::Ready, tnc), (true, vec![]));
    r.core.take_sent();
    r.click(s, dev::CALIBRATE);
    let sent = r.core.take_sent();
    assert!(sent.contains(&Command::Calibrate { port: PortId(0), minutes: 1 }), "{sent:?}");
}

/// It has a soundmodem send the test signals of its mode, if the core can.
#[test]
fn the_device_page_sends_test_signals() {
    use paxcore::TestSignal;
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let modem = |baudrate| {
        config::Device::new(config::DeviceKind::Soundmodem(config::SoundmodemSettings {
            baudrate,
            ..Default::default()
        }))
    };
    let addon = config::Device::new(config::DeviceKind::Addon(Default::default()));
    config.devices = vec![modem(1200), modem(9600), modem(300), addon];
    config.devices[2].disabled = true;
    // what the menu of the button has; none if it is grey
    let shown = |r: &mut Rig, s, row: usize| -> Vec<String> {
        let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(row));
        r.event(s, AppEvent::Control(Event::Change(dev::DEVICE_LIST.into())));
        let button = r.root(s).find(dev::CALIBRATE).unwrap();
        let items = button.menus[0].items.iter().filter(|i| i.visible);
        let items: Vec<String> = items.map(|i| i.name.clone()).collect();
        assert_eq!(button.enabled, !items.is_empty());
        items
    };
    let caption = |r: &mut Rig, s| r.root(s).find(dev::CALIBRATE).unwrap().caption().to_string();
    let mut r = Rig::with(&fonts, config.clone(), None);
    let s = device_page(&mut r);
    assert_eq!(shown(&mut r, s, 0), [dev::TEST_MARK, dev::TEST_SPACE, dev::TEST_ALTERNATING]);
    assert!(shown(&mut r, s, 2).is_empty(), "disabled");
    assert_eq!(shown(&mut r, s, 3), [dev::TEST_ALTERNATING]);
    assert_eq!(shown(&mut r, s, 1), [dev::TEST_ALTERNATING, dev::TEST_BIT_ERRORS]);
    r.core.take_sent();
    let tests = |r: &mut Rig| -> Vec<_> {
        let sent = r.core.take_sent();
        let tests = sent.iter().filter_map(|c| match c {
            Command::TestSignal { port, signal, seconds } => Some((port.0, *signal, *seconds)),
            _ => None,
        });
        tests.collect()
    };
    // the button opens the menu, which sends one; then the button stops it
    r.click(s, dev::CALIBRATE);
    assert!(r.h.popup_open(s));
    assert_eq!(tests(&mut r), []);
    r.click(s, dev::TEST_BIT_ERRORS);
    assert_eq!(tests(&mut r), [(1, TestSignal::BitErrors, 60)]);
    assert_eq!(caption(&mut r, s), i18n::form::devices::CALIBRATE_STOP.text());
    r.click(s, dev::CALIBRATE);
    assert_eq!(tests(&mut r), [(1, TestSignal::Alternating, 0)]);
    assert_eq!(caption(&mut r, s), i18n::form::devices::CALIBRATE.text());

    // a core of before has none
    let mut r = Rig::with(&fonts, config, None);
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    let s = device_page(&mut r);
    assert!(shown(&mut r, s, 0).is_empty());
}

#[test]
fn ctrl_up_and_down_move_the_device() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let kiss = |port: &str| {
        let tnc = config::TncSettings { port: port.into(), ..Default::default() };
        config::Device::new(config::DeviceKind::Kiss(tnc))
    };
    config.devices = vec![kiss("COM98"), kiss("COM99")];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let rows = |r: &mut Rig| -> Vec<String> {
        let lv = r.root(s).find_list(dev::DEVICE_LIST).unwrap();
        lv.rows.iter().map(|row| row.cells[1].clone()).collect()
    };
    // the device page shown
    let pc = r.root(s).find_mut(settings::PAGES).unwrap();
    let page = pc.children[crate::settings_form::PAGE_DEVICES].name.clone();
    pc.set_active_page(&page);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    r.root(s).layout(&fonts);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    assert!(r.h.set_focus(s, dev::DEVICE_LIST));
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Down, ctrl)), Flow::UsedUp);
    assert!(rows(&mut r)[0].starts_with("COM99"), "{:?}", rows(&mut r));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Up, ctrl)), Flow::UsedUp);
    assert!(rows(&mut r)[0].starts_with("COM98"));
    // without Ctrl the list moves its selection itself
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Down, Mods::default())), Flow::Continue);
}

/// The device page and the dialog of a soundmodem show how it receives; the core is asked only
/// while one of them is shown.
#[test]
fn a_soundmodem_shows_how_it_receives() {
    use crate::forms::soundmodem_device::{CLIPPED_COLOR, id as sm};
    use paxcore::{DeviceStatus, HeardFrame, PortId, SignalStats};
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Soundmodem(Default::default()))];
    let mut r = Rig::with(&fonts, config, None);
    let port = PortId(0);
    r.core(CoreEvent::PortStatus {
        port,
        status: DeviceStatus::Ready,
        detail: "Standard, 1200 Bd".into(),
        info: None,
    });
    let asked = |r: &mut Rig| {
        let sent = r.core.take_sent();
        sent.iter().filter(|c| matches!(c, Command::SignalStats { port: PortId(0), .. })).count()
    };
    let told = |r: &mut Rig, stats: Option<SignalStats>| {
        let request = paxcore::RequestId::default();
        r.core(CoreEvent::SignalStats { request, port, stats });
    };
    let main = r.main;
    assert_eq!(asked(&mut r), 0);
    r.menu(main_win::SETTINGS_ITEM);
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&mut r), 0, "another page");
    let s = device_page(&mut r);
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&mut r), 1);
    let heard =
        HeardFrame { from: "DB0ABC-1".into(), level: -12, quality: 87, ..Default::default() };
    let stats = SignalStats {
        level: -40,
        frames: 120,
        damaged: 2,
        last: Some(heard),
        ..Default::default()
    };
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    told(&mut r, Some(stats.clone()));
    let lv = r.root(s).find_list(dev::DEVICE_LIST).unwrap();
    assert_eq!(lv.rows[0].cells[2], "Bereit - -40 dB, 120 Frames, 2 beschädigt");
    assert_eq!(widgets::lists::selected_row(lv), Some(0));
    r.press(s, settings::CANCEL);
    r.event(main, AppEvent::Wake);
    asked(&mut r);
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&mut r), 0, "no window shows it");

    let s = device_page(&mut r);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(s, dev::PROPERTIES);
    let d = r.form(sm::FORM);
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&mut r), 1);
    assert_eq!(caption(r.root(d), sm::SIGNAL_STATE), "Das Gerät läuft nicht.");
    told(&mut r, Some(stats.clone()));
    let shown = |r: &mut Rig| {
        [sm::SIGNAL_DB, sm::SIGNAL_STATE, sm::SIGNAL_FRAMES, sm::SIGNAL_LAST]
            .map(|n| caption(r.root(d), n))
    };
    assert_eq!(shown(&mut r), ["-40 dB", "gut", "120", "DB0ABC-1: -12 dB, Güte 87 %"]);
    // the test signal of another station
    let test = |r: &mut Rig| [sm::SIGNAL_TEST, sm::SIGNAL_TEST_LAST].map(|n| caption(r.root(d), n));
    assert_eq!(test(&mut r), ["-", ""]);
    let errors = paxcore::BitErrors { bits: 96_000, errors: 12, last_bits: 10_000, last_errors: 1 };
    told(&mut r, Some(SignalStats { bit_errors: Some(errors), ..stats.clone() }));
    assert_eq!(test(&mut r), ["12 Fehler auf 96000 Bit", "zuletzt 1 auf 10000"]);
    // too strong now, whatever the last frame was
    told(&mut r, Some(SignalStats { level: 0, clipped: true, ..stats }));
    assert_eq!(shown(&mut r)[..2], ["0 dB", "übersteuert"]);
    match &r.root(d).find(sm::SIGNAL_LEVEL).unwrap().kind {
        Kind::Gauge(g) => assert_eq!((g.progress, g.fore), (0, CLIPPED_COLOR)),
        _ => panic!("no gauge"),
    }
    told(&mut r, None);
    assert_eq!(shown(&mut r)[..2], ["-", "Das Gerät läuft nicht."]);
}

/// The dialog of the port of another Paxon has the core ask it which ports it lends; only the
/// answer to the last question counts.
#[test]
fn the_ports_another_paxon_lends_are_asked_for() {
    use crate::forms::paxon_device::id as port;
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Paxon(Default::default()))];
    let mut r = Rig::with(&fonts, config, None);
    let s = device_page(&mut r);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(s, dev::PROPERTIES);
    let d = r.form(port::FORM);
    crate::controls::set_text(r.root(d), port::ACCESS, " paxon://connect?x ");
    let ask = |r: &mut Rig| {
        r.core.take_sent();
        r.click(d, port::ASK);
        match &r.core.take_sent()[..] {
            [Command::OtherPorts { request, access }] => (*request, access.clone()),
            c => panic!("{c:?}"),
        }
    };
    let (first, access) = ask(&mut r);
    assert_eq!(access, "paxon://connect?x");
    let line = "paxon://connect?name=a&key=abcdeabcdeabcdeabcdeabcde";
    crate::controls::set_text(r.root(d), port::ACCESS, line);
    crate::controls::set_text(r.root(d), port::ADDRESS, "shack:7041");
    assert_eq!(ask(&mut r).1, format!("{line}&address=shack%3A7041"));
    assert_eq!(caption(r.root(d), port::ANSWER), "Verbindung wird aufgebaut");
    let (second, _) = ask(&mut r);
    let told = |r: &mut Rig, request, id: &str| {
        let ports = vec![paxcore::LentPort { id: id.into(), ..Default::default() }];
        r.core(CoreEvent::OtherPorts { request, ports, error: String::new() });
    };
    told(&mut r, first, "KISS:COM1:0");
    assert_eq!(caption(r.root(d), port::ANSWER), "Verbindung wird aufgebaut");
    told(&mut r, second, "KISS:COM3:0");
    assert_eq!(crate::controls::combo_text(r.root(d), port::PORT), "KISS:COM3:0");
    r.close(d, DialogResult::Cancel);
    told(&mut r, second, "KISS:COM3:0");
}

/// F1 opens the handbook at the page of the dialog: of the settings' page shown, of the kind
/// of device in the form several kinds share; a message box has none.
#[test]
fn f1_opens_the_handbook() {
    let fonts = crate::resources::fonts();
    let kind = config::DeviceKind::Sixpack(Default::default());
    let devices = vec![config::Device::new(kind)];
    let mut r = Rig::with(&fonts, config::Config { devices, ..Default::default() }, None);
    let f1 = || AppEvent::KeyDown(Key::F(1), Mods::default());
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert_eq!(r.event(s, f1()), Flow::UsedUp);
    let pc = r.root(s).find_mut(settings::PAGES).unwrap();
    pc.set_active_page(settings::DEVICES_PAGE);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    r.event(s, f1());
    r.root(s).layout(&fonts);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(s, dev::PROPERTIES);
    let d = r.form(crate::forms::tnc_device::id::FORM);
    r.event(d, f1());
    let pages = ["first-start#callsign", "devices", "sixpack"];
    let urls = pages.map(|p| format!("https://paxon.app/hb/de/{p}"));
    assert_eq!(r.calls.borrow().urls, urls);
    // with Shift it is no help
    let shift = Mods { shift: true, ..Mods::default() };
    r.event(d, AppEvent::KeyDown(Key::F(1), shift));
    assert_eq!(r.calls.borrow().urls.len(), 3);
}

/// The core is connected anew without the answer of the other Paxon: the dialog says so.
#[test]
fn the_question_for_the_ports_of_another_paxon_is_lost() {
    use crate::forms::paxon_device::id as port;
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Paxon(Default::default()))];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let s = device_page(&mut r);
    let lv = r.root(s).find_list_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(s, dev::PROPERTIES);
    let d = r.form(port::FORM);
    r.click(d, port::ASK);
    r.core.link.lock().unwrap().as_mut().unwrap().generation = 1;
    r.event(main, AppEvent::Wake);
    assert_eq!(caption(r.root(d), port::ANSWER), i18n::main::CORE_REQUEST_LOST.text());
}
