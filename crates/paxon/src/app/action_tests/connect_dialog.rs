//! The connect dialog and the command dialog.

use super::*;

#[test]
fn the_command_dialog_connects_or_disconnects() {
    use crate::forms::command::id as command;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.form(main_win::FORM);
    let none = Mods::default();
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Escape, none)), Flow::UsedUp);
    let c = r.form(command::FORM);
    // another key is the controls'
    assert_eq!(r.event(c, AppEvent::KeyDown(Key::Char('x'), none)), Flow::Continue);
    // C connects: the connect dialog takes over
    r.event(c, AppEvent::KeyDown(Key::Char('C'), none));
    assert_eq!(r.h.find(command::FORM), None);
    let d = r.form(connect::FORM);
    r.close(d, DialogResult::Cancel);
    // Disconnect closes it, nothing follows
    r.event(main, AppEvent::KeyDown(Key::Escape, none));
    let c = r.form(command::FORM);
    r.event(c, AppEvent::Control(Event::Click(command::DISCONNECT.into())));
    assert_eq!(r.h.find(command::FORM), None);
    assert_eq!(r.h.find(connect::FORM), None);
}

#[test]
fn connect_dialog_ok_messages_and_reserve() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    let main = r.main;
    let enabled = |r: &mut Rig, d: FormId, n: &str| r.root(d).find(n).unwrap().enabled;
    // without a port OK stays off
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    assert_eq!(r.app.dialogs.find_mut::<ConnectDialog>().map(|(_, d)| d.channel), Some(Some(CH1)));
    assert!(!enabled(&mut r, d, connect::OK));
    r.close(d, DialogResult::Cancel);
    assert!(r.app.dialogs.find_mut::<ConnectDialog>().is_none());

    // a port the core does not know: the connect fails with a message on the dialog
    r.app.model.ports.states.insert(
        PortId(99),
        crate::app::PortState {
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(paxcore::PortInfo {
                name: "Testport".into(),
                id: "TEST99".into(),
                ready_text: String::new(),
                ..Default::default()
            }),
        },
    );
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    ui::set_text(r.root(d), connect::MY_CALL, "DG1FAZ");
    ui::set_text(r.root(d), connect::CALL, "");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    assert!(!enabled(&mut r, d, connect::OK));
    ui::set_text(r.root(d), connect::CALL, "DB0TST-16");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    assert!(enabled(&mut r, d, connect::OK));
    let combo = &r.root(d).find(connect::CALL).unwrap().kind;
    assert!(matches!(combo, Kind::ComboBox(c) if c.max_length == 250), "{combo:?}");
    // an invalid SSID: a beep, the dialog stays
    r.click(d, connect::OK);
    assert_eq!(r.calls.borrow().beeps, 1);
    assert!(r.app.dialogs.find_mut::<ConnectDialog>().is_some_and(|(_, d)| d.pending.is_none()));
    ui::set_text(r.root(d), connect::CALL, "DB0TST");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    // no port selected: "Kein Kanal ausgewählt."
    let lv = r.root(d).find_list_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(lv, None);
    r.click(d, connect::OK);
    let msg = r.form(msg_box::FORM);
    assert!(
        r.root(msg).find(msg_box::MESSAGE).map(|l| l.caption()).unwrap_or("").contains("Kanal"),
        "{:?}",
        r.h.names()
    );
    r.close(msg, DialogResult::Ok);
    let lv = r.root(d).find_list_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(lv, Some(0));
    r.click(d, connect::OK);
    assert!(!enabled(&mut r, d, connect::CANCEL));
    let sent = r.core.take_sent();
    let connect = sent.iter().find_map(|c| match c {
        Command::Connect { request, channel, port, my_call, path, .. } => {
            Some((*request, *channel, *port, my_call.as_str(), path.as_str()))
        }
        _ => None,
    });
    let Some((request, channel, port, my_call, path)) = connect else { panic!("no connect") };
    assert_eq!((channel, port, my_call, path), (Some(CH1), PortId(99), "DG1FAZ", "DB0TST"));
    // the answer to another connect is not the dialog's
    let no_device = Err(paxcore::ConnectError::NoDevice);
    let other = paxcore::RequestId(request.0 + 1);
    r.core(CoreEvent::ConnectResult { request: other, channel: Some(ch(1)), result: no_device });
    assert!(r.h.find(msg_box::FORM).is_none());
    assert!(!enabled(&mut r, d, connect::CANCEL));
    // the core knows no port 99
    r.core(CoreEvent::ConnectResult { request, channel: Some(ch(1)), result: no_device });
    assert!(r.h.find(msg_box::FORM).is_some(), "no message: {:?}", r.h.names());
    assert!(r.h.find(connect::FORM).is_some());
    assert!(enabled(&mut r, d, connect::CANCEL));
    assert!(enabled(&mut r, d, connect::OK));
}

#[test]
fn connect_dialog_function_keys_and_history() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    let main = r.main;
    r.app.model.ports.states.insert(
        PortId(99),
        crate::app::PortState {
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(paxcore::PortInfo {
                name: "Testport".into(),
                id: "TEST99".into(),
                ready_text: String::new(),
                ..Default::default()
            }),
        },
    );
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    let lv = r.root(d).find_list_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(lv, None);
    // F1 picks the only port, F2 has none: a beep
    assert_eq!(r.event(d, AppEvent::KeyDown(Key::F(1), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 0);
    let lv = r.root(d).find_list(connect::PORTS).unwrap();
    assert_eq!(widgets::lists::selected_row(lv), Some(0));
    assert_eq!(r.event(d, AppEvent::KeyDown(Key::F(2), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 1);
    r.close(d, DialogResult::Cancel);
    // the history keeps 50 entries
    for i in 0..60 {
        r.app.remember(&format!("DL{i}AA"), &format!("DB{i}ZZ"), "TEST99", false);
    }
    assert_eq!(r.app.config.run.history.own_callsigns.len(), 50);
    assert_eq!(r.app.config.run.history.stations.len(), 50);
    assert_eq!(r.app.config.run.history.stations[0].call, "DB59ZZ");
    // the last station is selected as the dialog opens: typing replaces it
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    let Kind::ComboBox(c) = &r.root(d).find(connect::CALL).unwrap().kind else { panic!() };
    assert_eq!((c.text.as_str(), c.edit.selection()), ("DB59ZZ", (0, 6)));
}

#[test]
fn connect_dialog_keeps_the_ports_it_shows() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let port = |name: &str, id: &str| crate::app::PortState {
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    };
    r.app.model.ports.states.insert(PortId(99), port("Testport", "TEST99"));
    // for the monitor: the port chosen becomes the port of the UI frames
    r.app.model.active = 0;
    let main = r.main;
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    ui::set_text(r.root(d), connect::MY_CALL, "DG1FAZ");
    ui::set_text(r.root(d), connect::CALL, "CQ");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    // a device gets ready while the dialog is open: its port would come before the one shown
    r.app.model.ports.states.insert(PortId(5), port("Neu", "NEW5"));
    assert_eq!(r.click(d, connect::OK), Flow::Close(DialogResult::Ok));
    assert_eq!(r.app.config.monitor.ui_port, "TEST99");
    assert_eq!(r.app.config.run.history.ui_destinations[0].port, "TEST99");
}

/// The connect dialog names an AXUDP channel by the device's name as set now, without one by
/// the other station's address.
#[test]
fn connect_dialog_names_axudp_channels() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let axudp = |host: &str, remote_port: u32, name: &str| {
        config::Device::new(config::DeviceKind::Axudp(config::AxudpSettings {
            host: host.into(),
            remote_port,
            name: name.into(),
            ..Default::default()
        }))
    };
    r.app.config.devices =
        vec![axudp("oe2xal.oe2wao.info", 10093, "OE2XAL"), axudp("stwo.biz", 10090, "")];
    r.app.model.ports.devices = vec![PortId(7), PortId(8)];
    for (no, name) in [(7, "AXUDP oe2xal.oe2wao.info:10093"), (8, "AXUDP stwo.biz:10090")] {
        let info = paxcore::PortInfo {
            name: name.into(),
            id: format!("AXUDP{no}"),
            ready_text: String::new(),
            ..Default::default()
        };
        let state = crate::app::PortState {
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(info),
        };
        r.app.model.ports.states.insert(PortId(no), state);
    }
    let main = r.main;
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    let rows = &r.root(d).find_list(connect::PORTS).unwrap().rows;
    let names: Vec<&str> = rows.iter().map(|row| row.cells[0].as_str()).collect();
    assert_eq!(names, ["AXUDP OE2XAL", "AXUDP stwo.biz:10090"]);
}

/// A name stands in place of the serial port of a TNC, and after the channels of a device with
/// several.
#[test]
fn connect_dialog_names_tnc_channels() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let name = String::from("70 cm");
    let kiss =
        config::TncSettings { port: "COM3".into(), name: name.clone(), ..Default::default() };
    let hostmode = config::HostmodeSerialSettings { name, ..Default::default() };
    r.app.config.devices = vec![
        config::Device::new(config::DeviceKind::Kiss(kiss)),
        config::Device::new(config::DeviceKind::HostmodeSerial(hostmode)),
    ];
    r.app.model.ports.devices = vec![PortId(7), PortId(8)];
    // (the name is new, the device has not opened again)
    let info = paxcore::PortInfo { name: "KISS COM3".into(), ..Default::default() };
    let state = crate::app::PortState {
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(info),
    };
    r.app.model.ports.states.insert(PortId(7), state);
    r.app.model.ports.link.insert(PortId(8));
    let radio = |n: u8, name: &str| paxcore::RadioPort {
        name: name.into(),
        handle: paxcore::RadioId::Port(n),
        id: format!("TNC{n}"),
    };
    let radios = vec![radio(1, "TNC3 Port 1"), radio(2, "TNC3 Port 2")];
    r.app.model.ports.radio.insert(PortId(8), radios);
    let names: Vec<String> = r.app.radio_channels().into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["KISS 70 cm", "TNC3 Port 1 70 cm", "TNC3 Port 2 70 cm"]);
}

/// The dialog opens as large as it was and no smaller than it opens first, always centred.
#[test]
fn the_connect_dialog_keeps_its_size() {
    use widgets::widget::Placement;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    let main = r.main;
    let open = |r: &mut Rig| {
        r.click(main, main_win::CONNECT);
        let d = r.form(connect::FORM);
        let root = r.root(d);
        assert_eq!(root.window().unwrap().placement, Placement::CenterOnOwner);
        let rects = [connect::CALL, connect::PORTS, connect::MY_CALL, connect::OK]
            .map(|n| root.find(n).unwrap().rect);
        (d, rects)
    };
    let (d, [call, ports, my_call, ok]) = open(&mut r);
    r.root(d).set_outer_size(516, 349, &fonts);
    // as the host stores where the window was
    r.root(d).window_mut().unwrap().placement = Placement::Saved { x: 17, y: 4, scale: None };
    r.close(d, DialogResult::Cancel);
    let kept = r.app.config.run.windows.connect;
    assert_eq!((kept.width, kept.height), (Some(516), Some(349)));
    assert_eq!((kept.x, kept.y, kept.dpi), (None, None, None));

    let (d, [call2, ports2, my_call2, ok2]) = open(&mut r);
    assert_eq!((call2.w, call2.h), (call.w + 200, call.h));
    assert_eq!((ports2.w, ports2.h), (ports.w + 200, ports.h + 100));
    assert_eq!(my_call2, my_call);
    assert_eq!((ok2.x, ok2.y, ok2.w), (ok.x + 100, ok.y, ok.w));
    r.close(d, DialogResult::Cancel);
    let kept = &mut r.app.config.run.windows.connect;
    (kept.width, kept.height) = (Some(100), Some(100));
    let (_, rects) = open(&mut r);
    assert_eq!(rects, [call, ports, my_call, ok]);
}

/// Without a connection to the core the connect does not go: the dialog says so and takes input
/// on, instead of waiting for an answer.
#[test]
fn a_connect_without_the_core_is_told_at_once() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.app.model.ports.states.insert(
        PortId(99),
        crate::app::PortState {
            status: paxcore::DeviceStatus::Ready,
            detail: String::new(),
            info: Some(paxcore::PortInfo {
                name: "Testport".into(),
                id: "TEST99".into(),
                ..Default::default()
            }),
        },
    );
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    ui::set_text(r.root(d), connect::MY_CALL, "DG1FAZ");
    ui::set_text(r.root(d), connect::CALL, "DB0ABC");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    r.core.refuse.store(true, std::sync::atomic::Ordering::SeqCst);
    r.click(d, connect::OK);
    assert!(ui::enabled(r.root(d), connect::OK) && ui::enabled(r.root(d), connect::CANCEL));
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = caption(r.root(msg), msg_box::MESSAGE);
    assert_eq!(text, i18n::main::CORE_REQUEST_LOST.text());
}
