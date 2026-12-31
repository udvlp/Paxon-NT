use super::*;

use crate::forms::modem_view::id as modem;
use paxcore::{ModemLevel, ModemStage, ModemView, RequestId};
use widgets::widget::{Kind, PlotShape};

const FM: PortId = PortId(0);
const HF: PortId = PortId(1);

/// Two extensions, the second with a name.
fn config_with_modems() -> config::Config {
    let addon = |input: &str, name: &str| {
        let (extension, input, name) = ("example".into(), input.into(), name.into());
        let s = config::AddonSettings { extension, input, name, ..Default::default() };
        config::Device::new(config::DeviceKind::Addon(s))
    };
    config::Config {
        devices: vec![addon("USB 1", ""), addon("USB 2", "20 m")],
        ..Default::default()
    }
}

/// They run and tell how they stand.
fn rig(fonts: &Fonts) -> Rig<'_> {
    let mut r = Rig::with(fonts, config_with_modems(), None);
    for port in [FM, HF] {
        let ports = vec![paxcore::RadioPort {
            name: "Example modem".into(),
            handle: paxcore::RadioId::Only,
            id: "EXAMPLE:".into(),
        }];
        let (device_name, version) = ("Example modem".into(), String::new());
        let (pings, views) = (false, true);
        r.core(CoreEvent::RadioPorts { port, device_name, version, ports, pings, views });
    }
    r
}

fn asked(r: &Rig) -> Option<(RequestId, PortId)> {
    let asks = |c: Command| match c {
        Command::ModemView { request, port } => Some((request, port)),
        _ => None,
    };
    r.core.take_sent().into_iter().filter_map(asks).next_back()
}

fn told(r: &mut Rig, (request, port): (RequestId, PortId), view: Option<ModemView>) {
    r.core(CoreEvent::ModemView { request, port, view: view.map(Box::new) });
}

fn linked() -> ModemView {
    ModemView {
        stage: ModemStage::Linked,
        width: "narrow".into(),
        my_call: "DL1ABC".into(),
        path: "DB0ABC".into(),
        sends: true,
        sent: Some(ModemLevel { level: 11, rate: 2682 }),
        heard: Some(ModemLevel { level: 4, rate: 175 }),
        snr: Some(-3),
        offset: Some(12),
        input: -9,
        waiting: 800,
        bytes_sent: 12_000,
        bytes_heard: 300,
        seconds: 96,
        frames: 40,
        damaged: 2,
        top: 3400,
        spectrum: vec![0, 75, 165, 255],
        points: vec![[64, 0], [-64, 3]],
        ..ModemView::default()
    }
}

fn plot(r: &mut Rig, w: FormId, name: &str) -> widgets::widget::Plot {
    match r.root(w).find(name).map(|c| &c.kind) {
        Some(Kind::Plot(p)) => p.clone(),
        _ => panic!("{name}"),
    }
}

/// The window shows the modem chosen as the core tells it, again and again.
#[test]
fn the_window_of_the_modems() {
    let fonts = crate::resources::fonts();
    let mut r = rig(&fonts);
    r.core.take_sent();
    r.menu(main_win::MODEM_VIEW_ITEM);
    let w = r.form(modem::FORM);
    assert_eq!(r.action(main_win::MODEM_VIEW, "Checked"), Some(true));
    assert!(!r.h.is_modal(w));
    let names = crate::controls::items(r.root(w), modem::DEVICE);
    assert_eq!(names, ["Example modem - USB 1", "20 m - USB 2"]);

    let first = asked(&r).expect("asked");
    assert_eq!(first.1, FM);
    told(&mut r, first, None);
    assert_eq!(caption(r.root(w), modem::STATE), "Nicht bereit");
    let main = r.main;
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&r), None, "not at once again");

    crate::controls::set_selected(r.root(w), modem::DEVICE, Some(1));
    r.event(w, AppEvent::Control(Event::Change(modem::DEVICE.into())));
    let second = asked(&r).expect("asked");
    assert_eq!(second.1, HF);
    told(&mut r, first, None);
    told(&mut r, second, Some(linked()));
    let shown = |r: &mut Rig, name: &str| caption(r.root(w), name);
    assert_eq!(shown(&mut r, modem::STATE), "DL1ABC verbunden mit DB0ABC");
    for (name, text) in [
        (modem::LEVEL_SENT, "11, 2682 bit/s"),
        (modem::LEVEL_HEARD, "4, 175 bit/s"),
        (modem::SNR, "-3 dB"),
        (modem::OFFSET, "+12 Hz"),
        (modem::INPUT, "-9 dB"),
        (modem::BYTES_SENT, "12000 Bytes, 1000 bit/s"),
        (modem::BYTES_HEARD, "300 Bytes, 25 bit/s"),
        (modem::WAITING, "800"),
        (modem::DURATION, "1:36"),
        (modem::FRAMES, "40, dazu 2 gestört"),
    ] {
        assert_eq!(shown(&mut r, name), text, "{name}");
    }
    let spectrum = plot(&mut r, w, modem::SPECTRUM);
    assert_eq!(spectrum.shape, PlotShape::Curve(vec![0.0, 0.0, 0.5, 1.0]));
    assert_eq!(spectrum.ticks.len(), 3);
    let PlotShape::Points(points) = plot(&mut r, w, modem::POINTS).shape else { panic!() };
    assert_eq!(points.len(), 2);

    r.menu(main_win::MODEM_VIEW_ITEM);
    assert!(r.h.find(modem::FORM).is_none() && r.app.ui.modem_view.is_none());
    assert_eq!(r.action(main_win::MODEM_VIEW, "Checked"), Some(false));
}

/// Without such a modem the menu does not offer it, and the window closes.
#[test]
fn the_window_needs_a_modem() {
    let fonts = crate::resources::fonts();
    let offered = |r: &mut Rig| {
        let main = r.main;
        r.event(main, AppEvent::Wake);
        r.root(main).find_item(main_win::MODEM_VIEW_ITEM).unwrap().visible
    };
    let mut r = Rig::new(&fonts);
    assert!(!offered(&mut r));
    let mut r = rig(&fonts);
    r.core(CoreEvent::Beacon { state: None });
    assert!(offered(&mut r));
    r.menu(main_win::MODEM_VIEW_ITEM);
    r.app.config.devices[0].disabled = true;
    r.core(CoreEvent::Beacon { state: None });
    let w = r.form(modem::FORM);
    assert_eq!(crate::controls::items(r.root(w), modem::DEVICE).len(), 1);
    r.app.config.devices[1].disabled = true;
    r.core(CoreEvent::Beacon { state: None });
    assert!(r.h.find(modem::FORM).is_none());
    assert!(!offered(&mut r));
}

/// Pictures of a modem coming in draw its window anew, several times a second, and no other
/// one; a wake with nothing to tell draws nothing.
#[test]
fn a_picture_of_the_modem_draws_only_its_window() {
    let fonts = widgets::Fonts::new(None, &[]);
    let mut r = rig(&fonts);
    let main = r.main;
    r.menu(main_win::MODEM_VIEW_ITEM);
    let request = asked(&r).expect("asked for the first picture");
    told(&mut r, request, Some(linked()));
    r.h.take_changed();
    r.event(main, AppEvent::Wake);
    assert_eq!(r.h.take_changed(), [""; 0]);
    // the next one is asked for after a pause
    let request = loop {
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.event(main, AppEvent::Wake);
        if let Some(request) = asked(&r) {
            break request;
        }
    };
    assert_eq!(r.h.take_changed(), [""; 0]);
    told(&mut r, request, Some(ModemView { seconds: 97, ..linked() }));
    assert_eq!(r.h.take_changed(), [modem::FORM]);
}
