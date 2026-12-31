use super::*;

use crate::forms::waterfall::id as fall;
use paxcore::{RequestId, Waterfall};
use widgets::widget::{Kind, Plot, PlotShape};

/// Two soundmodems, the second with a name.
fn config_with_soundmodems() -> config::Config {
    let modem = |input: &str, name: &str| {
        let (input, name) = (input.into(), name.into());
        let s = config::SoundmodemSettings { input, name, ..Default::default() };
        config::Device::new(config::DeviceKind::Soundmodem(s))
    };
    let devices = vec![modem("USB 1", ""), modem("USB 2", "30 m")];
    config::Config { devices, ..Default::default() }
}

fn asked(r: &Rig) -> Option<(RequestId, PortId, u64)> {
    let asks = |c: Command| match c {
        Command::Waterfall { request, port, from } => Some((request, port, from)),
        _ => None,
    };
    r.core.take_sent().into_iter().filter_map(asks).next_back()
}

/// The next question, after the pause.
fn asked_again(r: &mut Rig) -> (RequestId, PortId, u64) {
    let main = r.main;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.event(main, AppEvent::Wake);
        if let Some(asked) = asked(r) {
            return asked;
        }
    }
}

fn told(r: &mut Rig, request: RequestId, port: PortId, lines: Option<Waterfall>) {
    r.core(CoreEvent::Waterfall { request, port, lines });
}

/// Lines of four values, up to number `next`.
fn lines(next: u64, lines: Vec<u8>) -> Option<Waterfall> {
    Some(Waterfall { next, top: 3000, width: 4, marks: vec![1290, 1710], lines })
}

fn picture(r: &mut Rig) -> Plot {
    let w = r.form(fall::FORM);
    match &r.root(w).find(fall::PICTURE).unwrap().kind {
        Kind::Plot(p) => p.clone(),
        _ => unreachable!(),
    }
}

/// The window asks for the lines it does not have yet, shows them with the place of the signal,
/// and begins anew with another soundmodem.
#[test]
fn the_waterfall_grows_by_new_lines() {
    let fonts = widgets::Fonts::new(None, &[]);
    let mut r = Rig::with(&fonts, config_with_soundmodems(), None);
    r.menu(main_win::WATERFALL_ITEM);
    let w = r.form(fall::FORM);
    assert_eq!(crate::controls::items(r.root(w), fall::DEVICE).len(), 2);
    let (request, port, from) = asked(&r).expect("asked for the first lines");
    assert_eq!((port, from), (PortId(0), 0));
    told(&mut r, request, port, lines(12, vec![60, 60, 60, 200, 60, 60, 60, 60]));
    let p = picture(&mut r);
    assert_eq!(p.caption, "");
    let PlotShape::Rows { width, values, marks, next: 12, at } = &p.shape else { panic!("{p:?}") };
    assert!((8.0..12.0).contains(at), "it begins behind the newest: {at}");
    assert_eq!((*width, values.len()), (4, 8));
    assert_eq!(values[3], 255, "far above the noise");
    assert!(values[0] < 40, "the noise is dark: {}", values[0]);
    assert_eq!(marks[..], [0.43, 0.57]);
    assert_eq!(p.ticks.len(), 5);
    let (request, port, from) = asked_again(&mut r);
    assert_eq!(from, 12);
    // it moves up to the last line; then nothing new draws nothing
    let main = r.main;
    let at = |r: &mut Rig| match picture(r).shape {
        PlotShape::Rows { at, .. } => at,
        _ => unreachable!(),
    };
    while at(&mut r) < 12.0 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.event(main, AppEvent::Wake);
    }
    r.h.take_changed();
    told(&mut r, request, port, lines(12, Vec::new()));
    assert_eq!(r.h.take_changed(), [""; 0]);
    let (request, port, _) = asked_again(&mut r);
    told(&mut r, request, port, lines(13, vec![60; 4]));
    assert_eq!(r.h.take_changed(), [fall::FORM]);
    // the device does not run
    let (request, port, _) = asked_again(&mut r);
    told(&mut r, request, port, None);
    assert_ne!(picture(&mut r).caption, "");
    crate::controls::set_selected(r.root(w), fall::DEVICE, Some(1));
    r.event(w, AppEvent::Control(Event::Change(fall::DEVICE.into())));
    let (_, port, from) = asked(&r).unwrap_or_else(|| asked_again(&mut r));
    assert_eq!((port, from), (PortId(1), 0));
    let PlotShape::Rows { values, .. } = picture(&mut r).shape else { unreachable!() };
    assert!(values.is_empty());
}

/// The item is there with a soundmodem that is on, and a core that tells the spectrum; the
/// window closes with the last one.
#[test]
fn the_waterfall_needs_a_soundmodem() {
    let fonts = widgets::Fonts::new(None, &[]);
    let offered = |r: &mut Rig| {
        let main = r.main;
        r.core(CoreEvent::Beacon { state: None });
        r.root(main).find_item(main_win::WATERFALL_ITEM).unwrap().visible
    };
    assert!(!offered(&mut Rig::with(&fonts, config::Config::default(), None)));
    let mut r = Rig::with(&fonts, config_with_soundmodems(), None);
    assert!(offered(&mut r));
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(!offered(&mut r));
    r.core.old.store(false, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::WATERFALL_ITEM);
    for d in &mut r.app.config.devices {
        d.disabled = true;
    }
    assert!(!offered(&mut r));
    assert!(r.h.find(fall::FORM).is_none());
}
