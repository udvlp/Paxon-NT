//! The device status window and the order of the devices.

use super::*;

#[test]
fn device_status_toggles() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    assert!(!r.h.is_modal(ds));
    assert_eq!(r.action(main_win::DEVICE_STATUS, "Checked"), Some(true));
    // no narrower than designed; larger as the user likes, the state's column with it
    let win = r.root(ds).window_mut().unwrap();
    assert_eq!((win.min_width, win.max_width, win.outer_size), (391, 0, Some((391, 118))));
    win.outer_size = Some((600, 300));
    r.menu(main_win::DEVICE_STATUS_ITEM);
    assert!(r.h.find(dev_status::FORM).is_none());
    // the size is kept
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    assert_eq!(r.root(ds).window().unwrap().outer_size, Some((600, 300)));
    let list = r.root(ds).find(dev_status::DEVICE_LIST).unwrap().rect;
    assert_eq!((list.w, list.h), (375 + 209, 79 + 182));
    r.menu(main_win::DEVICE_STATUS_ITEM);
    assert_eq!(r.action(main_win::DEVICE_STATUS, "Checked"), Some(false));
    // the ports' mark in the menu bar does the same
    let main = r.main;
    r.click(main, main_win::PORTS_ITEM);
    assert!(r.h.find(dev_status::FORM).is_some());
}

#[test]
fn device_status_shows_kind_and_parameters() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = config::TncSettings { port: "COM99".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let mut r = Rig::with(&fonts, config, None);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    let rows = r.root(ds).find_list(dev_status::DEVICE_LIST).unwrap().rows.clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].cells[..2], ["KISS".to_string(), "COM99, 9600".to_string()]);
}

/// The context menu of the device status calibrates a 6PACK TNC or a PR430: its items are
/// there only while such a device is selected.
#[test]
fn device_status_calibrates_a_sixpack_tnc() {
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
    ];
    let mut r = Rig::with(&fonts, config, None);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    let select = |r: &mut Rig, row: usize| {
        let lv = r.root(ds).find_list_mut(dev_status::DEVICE_LIST).unwrap();
        widgets::lists::select_row(lv, Some(row));
        r.event(ds, AppEvent::Control(Event::Change(dev_status::DEVICE_LIST.into())));
        let lv = r.root(ds).find(dev_status::DEVICE_LIST).unwrap();
        let items = &lv.menus[0].items;
        assert_eq!(lv.popup_menu.as_deref(), Some(dev_status::DEVICE_MENU));
        assert_eq!(items.len(), 2);
        items.iter().all(|i| i.visible)
    };
    assert!(select(&mut r, 1));
    assert!(!select(&mut r, 0));
    assert!(select(&mut r, 2));
    assert!(select(&mut r, 1));
    assert_eq!(r.click(ds, dev_status::CALIBRATE), Flow::Continue);
    assert_eq!(r.click(ds, dev_status::CALIBRATE_STOP), Flow::Continue);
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

/// The device status window keeps its position also when the program ends with it open.
#[test]
fn device_status_position_is_kept_at_the_end() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    let scale = Some(widgets::Scale::from_dpi(120));
    r.root(ds).window_mut().unwrap().placement =
        widgets::widget::Placement::Saved { x: 12, y: 34, scale };
    r.menu(main_win::EXIT_ITEM);
    assert!(r.h.find(dev_status::FORM).is_none());
    let p = r.app.config.run.windows.device_status;
    assert_eq!((p.x, p.y, p.dpi), (Some(12), Some(34), Some(120)));
    // opened again at the next start: at the position with its scale
    let mut r = Rig::with(&fonts, r.app.config.clone(), None);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    let placement = r.root(ds).window().unwrap().placement;
    assert_eq!(placement, widgets::widget::Placement::Saved { x: 12, y: 34, scale });
}
