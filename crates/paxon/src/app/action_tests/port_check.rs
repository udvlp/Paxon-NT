use super::*;

use crate::forms::devices::id as dev;
use crate::forms::port_check::id as check;
use crate::forms::settings::id as settings;
use config::{Device, DeviceKind, TncSettings};
use paxcore::{ConnectError, PortFinding, PortPoint, RequestId, Verdict};
use widgets::lists;

fn point(verdict: Verdict, finding: PortFinding) -> PortPoint {
    PortPoint { verdict, finding }
}

fn asked(r: &Rig) -> Vec<Command> {
    let ours = |c: &Command| matches!(c, Command::CheckPort { .. } | Command::Ping { .. });
    r.core.take_sent().into_iter().filter(ours).collect()
}

fn told(r: &mut Rig, points: Vec<PortPoint>) {
    r.core(CoreEvent::PortCheck { request: RequestId(1), port: PortId(0), points });
}

/// The settings with a KISS TNC that runs, on the page of the devices.
fn rig(fonts: &Fonts) -> (Rig<'_>, FormId) {
    let tnc = TncSettings { port: "COM3".into(), ..Default::default() };
    let my_calls = vec![config::MyCall { call: "DL1ABC".into(), ..Default::default() }];
    let devices = vec![Device::new(DeviceKind::Kiss(tnc))];
    let c = config::Config { devices, my_calls, ..Default::default() };
    let mut r = Rig::with(fonts, c, None);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    (r, s)
}

#[test]
fn the_check_of_a_device() {
    let fonts = crate::resources::fonts();
    let (mut r, s) = rig(&fonts);
    asked(&r);
    r.click(s, dev::CHECK);
    let w = r.form(check::FORM);
    assert!(r.h.is_modal(w));
    assert!(caption(r.root(w), check::DEVICE).contains("COM3"));
    assert!(matches!(asked(&r)[..], [Command::CheckPort { port: PortId(0), .. }]));

    let good = point(Verdict::Good, PortFinding::Works);
    let quiet = point(Verdict::Unknown, PortFinding::HeardNothing { minutes: 12 });
    let silent = point(Verdict::Bad, PortFinding::TncSilent);
    told(&mut r, vec![good.clone(), silent]);
    let shown = |r: &mut Rig| {
        let lv = r.root(w).find_list(check::POINTS).unwrap();
        let rows: Vec<String> = lv.rows.iter().map(|row| row.cells.join("|")).collect();
        (rows, lists::selected_row(lv), caption(r.root(w), check::ADVICE))
    };
    // the first point that is wrong is selected, with what to do about it
    let (rows, selected, advice) = shown(&mut r);
    assert_eq!(rows, ["Gerät|in Ordnung|arbeitet", "TNC|Fehler|antwortet nicht"]);
    assert_eq!(selected, Some(1));
    assert_eq!(advice, i18n::form::port_check::TNC_SILENT_ADVICE.text());
    // the point stays selected while its finding changes
    let answers = point(Verdict::Good, PortFinding::TncAnswers);
    told(&mut r, vec![good, answers, quiet]);
    let (rows, selected, advice) = shown(&mut r);
    assert_eq!((rows.len(), selected), (3, Some(1)));
    assert_eq!(rows[2], "Gehört|offen|nichts in 12 min");
    assert_eq!(advice, i18n::form::port_check::NO_ADVICE.text());
    // another port's answer is not for it
    r.core(CoreEvent::PortCheck { request: RequestId(1), port: PortId(5), points: vec![] });
    assert_eq!(shown(&mut r).0.len(), 3);
}

/// A ping goes out only once a station is named and the button is clicked.
#[test]
fn the_ping_of_the_check() {
    use i18n::form::port_check as t;
    let fonts = crate::resources::fonts();
    let (mut r, s) = rig(&fonts);
    r.click(s, dev::CHECK);
    let w = r.form(check::FORM);
    asked(&r);
    assert!(!r.root(w).find(check::PING).unwrap().enabled);
    crate::controls::set_text(r.root(w), check::CALL, "db0abc");
    r.event(w, AppEvent::Control(Event::Change(check::CALL.into())));
    assert!(r.root(w).find(check::PING).unwrap().enabled);
    r.click(w, check::PING);
    let request = match &asked(&r)[..] {
        [Command::Ping { request, port: PortId(0), my_call, path }] => {
            assert_eq!((my_call.as_str(), path.as_str()), ("DL1ABC", "DB0ABC"));
            *request
        }
        other => panic!("{other:?}"),
    };
    let state = |r: &mut Rig| caption(r.root(w), check::PING_STATE);
    assert_eq!(state(&mut r), t::PING_WAITING.text());
    assert!(!r.root(w).find(check::PING).unwrap().enabled);
    r.core(CoreEvent::PingResult { request, ms: Some(900), error: None });
    assert_eq!(state(&mut r), i18n::tr!(t::PING_ANSWER, 900));
    r.click(w, check::PING);
    let Some(Command::Ping { request, .. }) = asked(&r).pop() else { panic!("no ping") };
    r.core(CoreEvent::PingResult { request, ms: None, error: Some(ConnectError::DeviceError) });
    assert_eq!(state(&mut r), "Gerätefehler.");
}

/// A core of before cannot check: no button.
#[test]
fn a_core_of_before_offers_no_check() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::with(&fonts, config::Config::default(), None);
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert!(!r.root(s).find(dev::CHECK).unwrap().visible);
}
