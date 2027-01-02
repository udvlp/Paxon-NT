//! Tests of the main window's placement, the connect dialog's calls and the settings dialog
//! with its device page.

use super::*;
use crate::Forms;
use crate::device_page::{DeviceClass, DeviceContext, DeviceOp, PortView};
use crate::forms::add_device::id as add_dev;
use crate::forms::axudp_device::id as axudp;
use crate::forms::callsign::id as callsign;
use crate::forms::devices::id as dev;
use crate::forms::display::id as display;
use crate::forms::flexnet_device::id as flexnet;
use crate::forms::general::id as general;
use crate::forms::hostmode_device::id as hostmode;
use crate::forms::main::id as main_win;
use crate::forms::message_box::id as msg_box;
use crate::forms::settings::id as settings;
use crate::forms::texts::id as texts;
use crate::settings_form::{self, Loader, Reply, SettingsDialog};
use crate::status_text::StatusText;
use config::Config;
use paxcore::DeviceStatus;
use paxcore::PortId;
use std::path::PathBuf;
use widgets::form::Align;
use widgets::lists;
use widgets::widget::{self, DialogResult, Kind};
use widgets::{Control, Fonts, Rect};

use super::connect_dlg::parse_call;
use super::core_events::sounds_for_received;
use super::main_window::store_placement;

/// The settings dialog of a core on this computer.
fn settings_dialog(
    forms: &Forms,
    fonts: &Fonts,
    config: &Config,
    devices: DeviceContext,
) -> Option<(Control, crate::settings_form::SettingsDialog)> {
    let folders = Some(crate::state::default_folders(None));
    super::settings_dlg::settings_dialog(
        forms,
        fonts,
        config,
        devices,
        folders,
        Some(Vec::new()),
        true,
    )
}

#[test]
fn received_line_ends_alone_do_not_sound() {
    assert!(sounds_for_received("Hallo\n"));
    assert!(sounds_for_received("x"));
    assert!(!sounds_for_received("\n"));
    assert!(!sounds_for_received("\n\n"));
    assert!(!sounds_for_received(""));
}

#[test]
fn calls_of_the_connect_dialog() {
    assert_eq!(parse_call("DB0XYZ-0", false).as_deref(), Some("DB0XYZ"));
    assert_eq!(parse_call("DG1FAZ-0", true).as_deref(), Some("DG1FAZ-0"));
    assert_eq!(parse_call("DB0XYZ-16", false), None);
    assert_eq!(parse_call("DB0XYZ-7", false).as_deref(), Some("DB0XYZ-7"));
}

/// A main window of `w` × `h` with a client panel holding `panels` (name, align, top,
/// height).
fn main_window(w: i32, h: i32, panels: &[(&str, Align, i32, i32)]) -> Control {
    let mut form = Control::new(
        main_win::FORM,
        Kind::Window(widget::Window::default()),
        Rect::new(0, 0, w, h),
    );
    let panel = Kind::Panel(widget::Panel::default());
    let mut client = form.new_child(main_win::CLIENT, panel.clone(), Rect::new(0, 0, w, 221));
    client.align = Align::Fill;
    for &(name, align, y, h) in panels {
        let mut p = client.new_child(name, panel.clone(), Rect::new(0, y, w, h));
        p.align = align;
        client.children.push(p);
    }
    form.children.push(client);
    form.layout(&Fonts::new(None, &[]));
    form
}

#[test]
fn main_window_where_it_was() {
    let fonts = Fonts::new(None, &[]);
    let mut form = main_window(
        581,
        300,
        &[(main_win::INPUT, Align::Bottom, 0, 32), (main_win::MONITOR, Align::Bottom, 0, 32)],
    );
    let mut w = config::MainWindow {
        x: Some(100),
        y: Some(-20),
        dpi: None,
        width: Some(900),
        height: Some(700),
        state: config::WindowState::Maximized,
        input_height: 80,
        monitor_height: 2,
        channel: None,
    };
    restore_placement(&mut form, &w, &fonts);
    let win = form.window().unwrap();
    assert_eq!(win.outer_size, Some((900, 700)));
    // stored without a scale (an older version): the host infers it
    assert_eq!(win.placement, widget::Placement::Saved { x: 100, y: -20, scale: None });
    assert_eq!(win.state, widget::WindowState::Maximized);
    assert_eq!((win.min_width, win.min_height), (340, 280));
    // below 4 pixels: the designed height
    assert_eq!(form.find(main_win::MONITOR).unwrap().rect.h, 32);
    assert_eq!(form.find(main_win::INPUT).unwrap().rect.h, 80);
    // the window closed elsewhere, restored
    let win = form.window_mut().unwrap();
    let at_150 = Some(widgets::Scale::from_dpi(144));
    win.placement = widget::Placement::Saved { x: 30, y: -20, scale: at_150 };
    win.state = widget::WindowState::Normal;
    store_placement(&form, &mut w);
    assert_eq!((w.x, w.y, w.width, w.height), (Some(30), Some(-20), Some(900), Some(700)));
    // with the scale, which comes back with the position
    assert_eq!(w.dpi, Some(144));
    restore_placement(&mut form, &w, &fonts);
    let saved = form.window().unwrap().placement;
    assert_eq!(saved, widget::Placement::Saved { x: 30, y: -20, scale: at_150 });
    assert_eq!(w.state, config::WindowState::Normal);
    assert_eq!((w.input_height, w.monitor_height), (80, 32));

    // Wayland tells no position: the size is kept all the same, and comes back without one
    let win = form.window_mut().unwrap();
    win.placement = widget::Placement::CenterOnScreen;
    win.outer_size = Some((640, 380));
    store_placement(&form, &mut w);
    assert_eq!((w.x, w.y, w.dpi, w.width, w.height), (None, None, None, Some(640), Some(380)));
    let mut form = main_window(581, 300, &[]);
    let designed = form.window().unwrap().placement;
    restore_placement(&mut form, &w, &fonts);
    let win = form.window().unwrap();
    assert_eq!(win.outer_size, Some((640, 380)));
    // not two thirds of the screen as at the first start
    assert_eq!(win.placement, designed);
}

#[test]
fn restored_panels_keep_their_order() {
    // the bottom-aligned panels as designed: splitter, input, channel bar, monitor
    let mut form = main_window(
        800,
        600,
        &[
            (main_win::OUTPUT, Align::Fill, 0, 128),
            (main_win::INPUT, Align::Bottom, 132, 32),
            (main_win::MONITOR, Align::Bottom, 189, 32),
            (main_win::CHANNEL_SPLITTER, Align::Bottom, 164, 25),
            (main_win::INPUT_SPLITTER, Align::Bottom, 128, 4),
        ],
    );
    let w = config::MainWindow {
        input_height: 142,
        monitor_height: 120,
        ..config::MainWindow::default()
    };
    restore_placement(&mut form, &w, &Fonts::new(None, &[]));
    let r = |n: &str| form.find(n).unwrap().rect;
    assert_eq!((r(main_win::INPUT).h, r(main_win::MONITOR).h), (142, 120));
    assert!(r(main_win::OUTPUT).bottom() <= r(main_win::INPUT_SPLITTER).y);
    assert_eq!(r(main_win::INPUT_SPLITTER).bottom(), r(main_win::INPUT).y);
    assert_eq!(r(main_win::INPUT).bottom(), r(main_win::CHANNEL_SPLITTER).y);
    assert_eq!(r(main_win::CHANNEL_SPLITTER).bottom(), r(main_win::MONITOR).y);
}

const FORMS: Forms = Forms::new(i18n::Language::German);

fn axudp(host: &str, local_port: u32) -> config::Device {
    config::Device::new(config::DeviceKind::Axudp(config::AxudpSettings {
        host: host.into(),
        remote_port: 10093,
        local_port,
        ..Default::default()
    }))
}

/// The running devices of `config`, each port in `status`.
fn running(config: &Config, status: DeviceStatus) -> DeviceContext {
    let mut ctx = DeviceContext::numbered(config.devices.len());
    for p in ctx.ports.clone() {
        let view = PortView {
            status: Some(status),
            text: status.text().to_string(),
            ..PortView::default()
        };
        ctx.views.insert(p, view);
    }
    ctx
}

/// Clicks `button` of the settings dialog as the program does.
fn click(d: &mut SettingsDialog, dialog: &mut Control, button: &str, fonts: &Fonts) -> Reply {
    let load = |unit: &str| FORMS.load(unit, fonts).ok();
    d.click(dialog, button, &Loader { fonts, load: &load })
}

/// Closes `modal` (shown by the settings dialog) with `result`.
fn close(d: &mut SettingsDialog, dialog: &mut Control, modal: &Control, result: DialogResult) {
    let reply = close_reply(d, dialog, modal, result);
    assert!(matches!(reply, Reply::Done));
}

/// Closes `modal` with `result`: what the settings dialog does next.
fn close_reply(
    d: &mut SettingsDialog,
    dialog: &mut Control,
    modal: &Control,
    result: DialogResult,
) -> Reply {
    assert!(d.owns_modal(&modal.name), "{}", modal.name);
    let fonts = &crate::resources::fonts();
    let load = |unit: &str| FORMS.load(unit, fonts).ok();
    d.modal_closed(dialog, modal, result, &Loader { fonts, load: &load })
}

fn shown(reply: Reply) -> Control {
    match reply {
        Reply::Show(c) => *c,
        _ => panic!("no dialog shown"),
    }
}

fn select_device(dialog: &mut Control, i: usize) {
    let lv = dialog.find_list_mut(crate::device_page::LIST).unwrap();
    lists::select_row(lv, Some(i));
}

fn device_rows(dialog: &Control) -> usize {
    dialog.find_list(crate::device_page::LIST).unwrap().rows.len()
}

fn classes(form: &Control) -> Vec<String> {
    crate::controls::items(form, add_dev::KINDS)
}

fn axudp_of(config: &Config, i: usize) -> config::AxudpSettings {
    match &config.devices[i].kind {
        config::DeviceKind::Axudp(a) => a.clone(),
        k => panic!("{k:?}"),
    }
}

/// The kinds of device the add dialog offers for a core on `system`: FlexNet on Windows only.
fn kinds_on(system: &str) -> Vec<String> {
    let flexnet: &[&str] = if system == "windows" { &["PC/FlexNet"] } else { &[] };
    [
        &["6PACK", "AATiS", "AGWPE", "AXIP", "AXUDP", "AXUDP-Userzugang"][..],
        &["Hostmode", "IPKISS", "KISS seriell", "KISS über TCP"],
        flexnet,
        &["PR430", "SCS PACTOR/PR", "Soundmodem", "SRP", "TNC7multi"],
    ]
    .concat()
    .into_iter()
    .map(String::from)
    .collect()
}

/// The add dialog offers the kinds of device of the core's system, not of the window's: a
/// window on Windows sets up a core on a Raspberry Pi.
#[test]
fn the_kinds_of_device_are_those_of_the_core_system() {
    let fonts = crate::resources::fonts();
    let config = Config::default();
    for system in ["linux", "windows", "macos"] {
        let mut ctx = running(&config, DeviceStatus::Ready);
        ctx.hardware.system = system.into();
        let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
        let add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
        assert_eq!(classes(&add), kinds_on(system), "{system}");
    }
}

/// The add dialog says of the kind selected what it is for and what it needs.
#[test]
fn the_add_dialog_describes_the_kind_selected() {
    let fonts = crate::resources::fonts();
    let config = Config::default();
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let mut add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    let about = |c: &Control| crate::controls::text(c, add_dev::ABOUT).unwrap();
    assert!(about(&add).starts_with("TNCs mit 6PACK-Firmware"), "{}", about(&add));
    let mut seen = vec![about(&add)];
    for i in 1..classes(&add).len() {
        crate::device_page::select_class(&mut add, i);
        assert!(d.modal_event(&mut add, &Event::Change(add_dev::KINDS.into())).is_none());
        assert!(about(&add).contains("\n\nVoraussetzungen: "), "{}", classes(&add)[i]);
        assert!(!seen.contains(&about(&add)), "{}", classes(&add)[i]);
        seen.push(about(&add));
    }
}

/// A core of before that does not know AGWPE devices: the add dialog offers none.
#[test]
fn a_core_of_before_is_offered_no_agwpe_device() {
    let fonts = crate::resources::fonts();
    let config = Config::default();
    let ctx = DeviceContext {
        unknown: vec![DeviceClass::Agwpe],
        ..running(&config, DeviceStatus::Ready)
    };
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let kinds = classes(&shown(click(&mut d, &mut dialog, dev::ADD, &fonts)));
    assert!(!kinds.iter().any(|k| k == "AGWPE") && kinds.iter().any(|k| k == "AXUDP"));
}

/// Einstellungen, Geräte, Hinzufügen, AXUDP, OK: the settings get the device, the core
/// its port.
#[test]
fn adding_a_device_starts_it() {
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10093)], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_rows(&dialog), 1);
    let mut add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    assert_eq!(add.name, add_dev::FORM);
    // (a core that has not told its system: that of the window)
    assert_eq!(classes(&add), kinds_on(std::env::consts::OS));
    let kind = classes(&add).iter().position(|c| c == "AXUDP").expect("AXUDP offered");
    crate::device_page::select_class(&mut add, kind);
    // its settings at once
    let mut props = shown(close_reply(&mut d, &mut dialog, &add, DialogResult::Ok));
    assert_eq!(props.name, axudp::FORM);
    assert_eq!(device_rows(&dialog), 2);
    crate::controls::set_text(&mut props, axudp::HOST, "10.0.0.2");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    // nothing applied yet
    assert_eq!(config.devices.len(), 1);
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(ops, [DeviceOp::Start { port: PortId(1), index: 1 }]);
    assert_eq!(config.devices.len(), 2);
    assert_eq!(axudp_of(&config, 1).host, "10.0.0.2");
    assert_eq!(d.devices().ports(), [Some(PortId(0)), Some(PortId(1))]);
    // the core reports it ready; applied again: nothing more to do
    let view = PortView {
        status: Some(DeviceStatus::Ready),
        text: "Bereit".into(),
        ..PortView::default()
    };
    d.port_status(&mut dialog, PortId(1), view);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
}

/// Cancel in the class dialog: no device.
#[test]
fn a_cancelled_device_is_not_added() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    config.devices.clear();
    let (mut dialog, mut d) =
        settings_dialog(&FORMS, &fonts, &config, DeviceContext::numbered(0)).unwrap();
    let add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    close(&mut d, &mut dialog, &add, DialogResult::Cancel);
    assert_eq!(device_rows(&dialog), 0);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert!(config.devices.is_empty());
}

/// Adds a FlexNet device: the message shown instead, if there is one.
fn add_flexnet(d: &mut SettingsDialog, dialog: &mut Control, fonts: &Fonts) -> Option<String> {
    add_class(d, dialog, "PC/FlexNet", fonts)
}

/// Adds a device of the kind `name`: the message shown instead, if there is one.
fn add_class(
    d: &mut SettingsDialog,
    dialog: &mut Control,
    name: &str,
    fonts: &Fonts,
) -> Option<String> {
    let mut add = shown(click(d, dialog, dev::ADD, fonts));
    let i = classes(&add).iter().position(|c| c == name).expect("offered");
    crate::device_page::select_class(&mut add, i);
    match close_reply(d, dialog, &add, DialogResult::Ok) {
        Reply::Show(msg) => {
            assert_eq!(msg.name, msg_box::FORM);
            let text = msg.find(msg_box::MESSAGE).unwrap().caption().to_string();
            close(d, dialog, &msg, DialogResult::Ok);
            Some(text)
        }
        _ => None,
    }
}

/// One FlexNet device at most: FlexNet stays in the list, a second one gets the reason why
/// not (also while a removed one still runs); at most 32 devices.
#[test]
fn device_classes_and_the_limit() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Flexnet(Default::default()))];
    // FlexNet is offered for a core on Windows only, whatever the window's system
    let mut ctx = DeviceContext::numbered(1);
    ctx.hardware.system = "windows".into();
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let text = add_flexnet(&mut d, &mut dialog, &fonts);
    assert_eq!(text.as_deref(), Some(i18n::devices::FLEXNET_EXISTS.text()));
    assert_eq!(device_rows(&dialog), 1);
    select_device(&mut dialog, 0);
    let ask = shown(click(&mut d, &mut dialog, dev::REMOVE, &fonts));
    close(&mut d, &mut dialog, &ask, DialogResult::Yes);
    let text = add_flexnet(&mut d, &mut dialog, &fonts);
    assert_eq!(text.as_deref(), Some(i18n::devices::FLEXNET_REMOVED.text()));
    assert_eq!(device_rows(&dialog), 0);
    // applied: the removed one has stopped, a new one can be added
    d.apply(&mut dialog, &mut config);
    assert_eq!(add_flexnet(&mut d, &mut dialog, &fonts), None);
    assert_eq!(device_rows(&dialog), 1);

    config.devices = (0..32).map(|i| axudp("10.0.0.1", 10000 + i)).collect();
    let (mut dialog, mut d) =
        settings_dialog(&FORMS, &fonts, &config, DeviceContext::numbered(32)).unwrap();
    let msg = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    assert_eq!(msg.name, msg_box::FORM);
    close(&mut d, &mut dialog, &msg, DialogResult::Ok);
    assert_eq!(device_rows(&dialog), 32);
}

/// Eigenschaften of a running FlexNet: the kernel's version and its channels.
#[test]
fn flexnet_properties_name_the_kernel() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::Flexnet(Default::default()))];
    let mut ctx = running(&config, DeviceStatus::Ready);
    let port = ctx.ports[0];
    let view = ctx.views.get_mut(&port).unwrap();
    view.version = "PC/FlexNet Kernel Version 3.3h mit Digipeater-Modul".into();
    view.radio = vec![(paxcore::RadioId::Port(16), "FlexNet Digi".into())];
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(
        crate::controls::caption(&props, flexnet::HEADING).as_deref(),
        Some("PC/FlexNet Kernel Version 3.3h mit Digipeater-Modul")
    );
    assert_eq!(crate::controls::items(&props, flexnet::CHANNELS), ["16 FlexNet Digi"]);
}

/// Entfernen asks first; the core ends the port when applied.
#[test]
fn removing_a_device_ends_its_port() {
    let fonts = crate::resources::fonts();
    let mut config = Config {
        devices: vec![axudp("10.0.0.1", 10093), axudp("10.0.0.2", 10094)],
        ..Config::default()
    };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let ask = shown(click(&mut d, &mut dialog, dev::REMOVE, &fonts));
    assert_eq!(ask.name, msg_box::FORM);
    close(&mut d, &mut dialog, &ask, DialogResult::No);
    assert_eq!(device_rows(&dialog), 2);
    select_device(&mut dialog, 0);
    let ask = shown(click(&mut d, &mut dialog, dev::REMOVE, &fonts));
    close(&mut d, &mut dialog, &ask, DialogResult::Yes);
    assert_eq!(device_rows(&dialog), 1);
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(ops, [DeviceOp::Remove { port: PortId(0) }]);
    assert_eq!(config.devices.len(), 1);
    assert_eq!(axudp_of(&config, 0).host, "10.0.0.2");
    assert_eq!(d.devices().ports(), [Some(PortId(1))]);
}

/// Nach oben / Nach unten reorder the devices without restarting them.
#[test]
fn moving_a_device_keeps_it_running() {
    let fonts = crate::resources::fonts();
    let mut config = Config {
        devices: vec![axudp("10.0.0.1", 10093), axudp("10.0.0.2", 10094)],
        ..Config::default()
    };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 1);
    click(&mut d, &mut dialog, dev::UP, &fonts);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(axudp_of(&config, 0).host, "10.0.0.2");
    assert_eq!(axudp_of(&config, 1).host, "10.0.0.1");
    assert_eq!(d.devices().ports(), [Some(PortId(1)), Some(PortId(0))]);
    click(&mut d, &mut dialog, dev::DOWN, &fonts);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(axudp_of(&config, 0).host, "10.0.0.1");
}

/// A device dragged to another row takes that place, those between move up or down; the node,
/// which is not listed, keeps its own. The device is selected and scrolled into view.
#[test]
fn a_device_dragged_moves_past_the_others() {
    let fonts = crate::resources::fonts();
    let node = config::Device::new(config::DeviceKind::Node(Default::default()));
    let mut devices: Vec<_> = (1..=4).map(|i| axudp(&format!("10.0.0.{i}"), 10092 + i)).collect();
    devices.insert(1, node);
    let mut config = Config { devices, ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let list = crate::device_page::LIST;
    let hosts = |devices: &[config::Device]| -> Vec<String> {
        let host = |d: &config::Device| match &d.kind {
            config::DeviceKind::Axudp(a) => a.host.clone(),
            _ => "node".into(),
        };
        devices.iter().map(host).collect()
    };
    d.row_moved(&mut dialog, list, 0, 3);
    let lv = dialog.find_list(list).unwrap();
    assert_eq!((lists::selected_row(lv), lv.show), (Some(3), Some(3)));
    let now = hosts(&d.devices().devices());
    assert_eq!(now, ["10.0.0.2", "node", "10.0.0.3", "10.0.0.4", "10.0.0.1"]);
    d.row_moved(&mut dialog, list, 2, 0);
    // a place that is not there any more
    d.row_moved(&mut dialog, list, 0, 4);
    // no device starts again; the node takes the new numbers of its ports, and runs on
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(ops, [DeviceOp::Start { port: PortId(1), index: 1 }]);
    assert_eq!(hosts(&config.devices), ["10.0.0.4", "node", "10.0.0.2", "10.0.0.3", "10.0.0.1"]);
}

fn kiss(port: &str, baudrate: u32) -> config::Device {
    config::Device::new(config::DeviceKind::Kiss(config::TncSettings {
        port: port.into(),
        baudrate,
        ..Default::default()
    }))
}

/// The check box of device `i` ticked or cleared, as a click does, reported to the dialog.
fn tick(d: &mut SettingsDialog, dialog: &mut Control, i: usize, on: bool) {
    let lv = dialog.find_list_mut(crate::device_page::LIST).unwrap();
    lv.rows[i].check = widgets::lists::RowCheck::checked(on);
    assert!(d.change(dialog, crate::device_page::LIST));
}

fn device_cells(dialog: &Control, column: usize) -> Vec<String> {
    let lv = dialog.find_list(crate::device_page::LIST).unwrap();
    lv.rows.iter().map(|r| r.cells[column].clone()).collect()
}

fn device_checks(dialog: &Control) -> Vec<bool> {
    let lv = dialog.find_list(crate::device_page::LIST).unwrap();
    lv.rows.iter().map(|r| r.check.is_checked()).collect()
}

/// Two devices on the same serial port, one of them disabled: its check box is cleared and it
/// shows as disabled, not as failed. Swapping the two ends the running one before the other
/// starts, so that it finds the port free; the disabled one keeps its port number.
#[test]
fn disabling_a_device_frees_its_port() {
    let fonts = crate::resources::fonts();
    let mut config =
        Config { devices: vec![kiss("COM3", 9600), kiss("COM3", 1200)], ..Config::default() };
    config.devices[0].disabled = true;
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_checks(&dialog), [false, true]);
    assert_eq!(device_cells(&dialog, 1), ["COM3, 9600", "COM3, 1200"]);
    assert_eq!(device_cells(&dialog, 2), ["Deaktiviert", "Bereit"]);

    tick(&mut d, &mut dialog, 0, true);
    tick(&mut d, &mut dialog, 1, false);
    // nothing happens before Übernehmen
    assert_eq!(device_cells(&dialog, 2), ["Deaktiviert", "Bereit"]);
    assert!(config.devices[0].disabled);
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(
        ops,
        [DeviceOp::Remove { port: PortId(1) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
    assert_eq!((config.devices[0].disabled, config.devices[1].disabled), (false, true));
    assert_eq!(d.devices().ports(), [Some(PortId(0)), Some(PortId(1))]);
    assert_eq!(device_cells(&dialog, 2), ["Init", "Deaktiviert"]);
    assert_eq!(device_checks(&dialog), [true, false]);
    // the core's last word about the ended port changes nothing
    let view = PortView {
        status: Some(DeviceStatus::Inactive),
        text: "Inaktiv".into(),
        ..PortView::default()
    };
    d.port_status(&mut dialog, PortId(1), view);
    assert_eq!(device_cells(&dialog, 2)[1], "Deaktiviert");
    let ready = PortView {
        status: Some(DeviceStatus::Ready),
        text: "Bereit".into(),
        ..PortView::default()
    };
    d.port_status(&mut dialog, PortId(0), ready);
    assert_eq!(d.apply(&mut dialog, &mut config), []);

    // a device added and disabled before it is applied does not start; removed, it has
    // nothing to end
    let mut add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    crate::device_page::select_class(&mut add, 2);
    // (its settings cancelled: it stays with the preset ones)
    let props = shown(close_reply(&mut d, &mut dialog, &add, DialogResult::Ok));
    close(&mut d, &mut dialog, &props, DialogResult::Cancel);
    tick(&mut d, &mut dialog, 2, false);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(d.devices().ports(), [Some(PortId(0)), Some(PortId(1)), Some(PortId(2))]);
    assert!(config.devices[2].disabled);
    select_device(&mut dialog, 1);
    let ask = shown(click(&mut d, &mut dialog, dev::REMOVE, &fonts));
    close(&mut d, &mut dialog, &ask, DialogResult::Yes);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(d.devices().ports(), [Some(PortId(0)), Some(PortId(2))]);
    // enabled: it starts
    tick(&mut d, &mut dialog, 1, true);
    assert_eq!(d.apply(&mut dialog, &mut config), [DeviceOp::Start { port: PortId(2), index: 1 }]);
}

/// Eigenschaften of an AXUDP device: a new address restarts it, a new keepalive goes to the
/// running device, numbers out of range are clamped or ignored.
#[test]
fn axudp_properties() {
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10093)], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(props.name, axudp::FORM);
    assert_eq!(crate::controls::text(&props, axudp::HOST).as_deref(), Some("10.0.0.1"));
    crate::controls::set_text(&mut props, axudp::KEEPALIVE, "100000");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::SetKeepalive { port: PortId(0), seconds: devices::axudp::MAX_KEEPALIVE }]
    );
    assert_eq!(axudp_of(&config, 0).keepalive, devices::axudp::MAX_KEEPALIVE);

    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_text(&mut props, axudp::LOCAL_PORT, "70000");
    crate::controls::set_text(&mut props, axudp::HOST, " 10.0.0.9 ");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
    let a = axudp_of(&config, 0);
    assert_eq!((a.host.as_str(), a.local_port), ("10.0.0.9", 65535));

    // Abbrechen in the device dialog changes nothing
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_text(&mut props, axudp::HOST, "10.0.0.3");
    close(&mut d, &mut dialog, &props, DialogResult::Cancel);
    d.apply(&mut dialog, &mut config);
    assert_eq!(axudp_of(&config, 0).host, "10.0.0.9");
}

/// The name of an AXUDP device stands after its status, its address as its parameters; a new
/// name shows at once and does not restart the device.
#[test]
fn axudp_name_after_the_status() {
    let fonts = crate::resources::fonts();
    let mut config = Config {
        devices: vec![axudp("db0xyz.de", 10093), axudp("44.1.2.3", 10094)],
        ..Config::default()
    };
    let mut ctx = running(&config, DeviceStatus::Ready);
    // the core's text of an earlier version: the address
    for v in ctx.views.values_mut() {
        v.text = "Bereit - db0xyz.de:10093".into();
    }
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_cells(&dialog, 1), ["db0xyz.de:10093", "44.1.2.3:10093"]);
    assert_eq!(device_cells(&dialog, 2), ["Bereit", "Bereit"]);

    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(crate::controls::text(&props, axudp::NAME).as_deref(), Some(""));
    crate::controls::set_text(&mut props, axudp::NAME, " DB0XYZ Digi ");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(axudp_of(&config, 0).name, "DB0XYZ Digi");
    assert_eq!(device_cells(&dialog, 2), ["Bereit - DB0XYZ Digi", "Bereit"]);
    // disabled: the name stays after the status
    let mut off = config.clone();
    off.devices[0].disabled = true;
    let (page, _) =
        settings_dialog(&FORMS, &fonts, &off, running(&off, DeviceStatus::Ready)).unwrap();
    assert_eq!(device_cells(&page, 2), ["Deaktiviert - DB0XYZ Digi", "Bereit"]);
    // the dialog shows it again
    let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(crate::controls::text(&props, axudp::NAME).as_deref(), Some("DB0XYZ Digi"));
    close(&mut d, &mut dialog, &props, DialogResult::Cancel);
}

/// Every kind of device has a name in its settings dialog: it stands after the status, with
/// what the device tells besides its parameters, and a new one does not restart the device. For
/// a core of before only AXUDP and AXIP devices have one.
#[test]
fn every_device_has_a_name() {
    use crate::device_page::DeviceClass;
    use crate::forms::device_name::NAME;
    let fonts = crate::resources::fonts();
    let classes: Vec<DeviceClass> =
        DeviceClass::ALL.into_iter().filter(|&c| c != DeviceClass::Node).collect();
    let devices = classes.iter().map(|c| config::Device::new(c.new_device())).collect();
    let mut config = Config { devices, ..Config::default() };
    let mut ctx = running(&config, DeviceStatus::Ready);
    let (_, before) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    let direwolf = classes.iter().position(|&c| c == DeviceClass::Direwolf).unwrap();
    let agwpe = classes.iter().position(|&c| c == DeviceClass::Agwpe).unwrap();
    for (i, detail) in [(direwolf, "DIREWOLF 1.7, localhost:8001"), (agwpe, "localhost:8000")] {
        let view = ctx.views.get_mut(&before.devices().ports()[i].unwrap()).unwrap();
        (view.detail, view.text) = (detail.into(), format!("Bereit - {detail}"));
    }
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    for (i, class) in classes.iter().enumerate() {
        select_device(&mut dialog, i);
        let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
        assert_eq!(props.name, class.form());
        assert!(props.find(NAME).unwrap().enabled, "{class:?}");
        crate::controls::set_text(&mut props, NAME, &format!(" Nr. {i} "));
        close(&mut d, &mut dialog, &props, DialogResult::Ok);
    }
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    let cells = device_cells(&dialog, 2);
    for (i, class) in classes.iter().enumerate() {
        assert_eq!(config.devices[i].kind.name(), Some(format!("Nr. {i}").as_str()), "{class:?}");
        let more = if i == direwolf { ", DIREWOLF 1.7, localhost:8001" } else { "" };
        assert_eq!(cells[i], format!("Bereit - Nr. {i}{more}"), "{class:?}");
    }

    ctx.names_devices = false;
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    for (i, class) in classes.iter().enumerate() {
        select_device(&mut dialog, i);
        let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
        let named = matches!(class, DeviceClass::Axudp | DeviceClass::Axip);
        assert_eq!(props.find(NAME).unwrap().enabled, named, "{class:?}");
        close(&mut d, &mut dialog, &props, DialogResult::Cancel);
    }
}

/// The user access: its UDP port stands for its parameters, and the stations it knows after
/// "Ready"; another port or passing frames on directly restarts it, a new name does not.
#[test]
fn axudp_users_properties() {
    use crate::controls::{checked, set_checked, set_text, text};
    use crate::forms::axudp_users_device::id as users;
    let fonts = crate::resources::fonts();
    let settings = config::AxudpUsersSettings::default();
    let device = config::Device::new(config::DeviceKind::AxudpUsers(settings.clone()));
    let mut config = Config { devices: vec![device], ..Config::default() };
    let mut ctx = running(&config, DeviceStatus::Ready);
    let (_, before) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    let view = ctx.views.get_mut(&before.devices().ports()[0].unwrap()).unwrap();
    let known = "bekannte Stationen: 3";
    (view.detail, view.text) = (known.into(), format!("Bereit - {known}"));
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_cells(&dialog, 0), ["AXUDP-Userzugang"]);
    assert_eq!(device_cells(&dialog, 1), ["UDP-Port 10093"]);
    assert_eq!(device_cells(&dialog, 2), [format!("Bereit - {known}")]);
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(props.name, users::FORM);
    assert_eq!(text(&props, users::LOCAL_PORT).as_deref(), Some("10093"));
    assert_eq!(checked(&props, users::DIRECT), Some(false));
    set_text(&mut props, users::NAME, "Zugang");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(device_cells(&dialog, 2), [format!("Bereit - Zugang, {known}")]);

    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    set_text(&mut props, users::LOCAL_PORT, "99999");
    set_checked(&mut props, users::DIRECT, true);
    // (a core of before does not know the login)
    assert!(!props.find(users::LOGIN).unwrap().enabled);
    set_checked(&mut props, users::LOGIN, true);
    set_text(&mut props, users::USERS, " DL1ABC 0123456789abcdefghij\n\nDL2XYZ x");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
    let config::DeviceKind::AxudpUsers(a) = &config.devices[0].kind else { panic!("access") };
    let wanted = config::AxudpUsersSettings {
        name: "Zugang".into(),
        local_port: 65535,
        direct: true,
        login: true,
        users: vec!["DL1ABC 0123456789abcdefghij".into(), "DL2XYZ x".into()],
        ..settings
    };
    assert_eq!(*a, wanted);
}

/// A device is lent and taken back with the button, once the page is applied, and goes on
/// running. The list says to whom; the kinds that cannot be lent leave the button grey, and a
/// core of before all.
#[test]
fn a_device_is_lent_and_taken_back() {
    let fonts = crate::resources::fonts();
    let axudp = config::AxudpSettings { name: "Hill".into(), ..Default::default() };
    let devices = [
        config::DeviceKind::Axudp(axudp),
        config::DeviceKind::Flexnet(Default::default()),
        config::DeviceKind::Paxon(Default::default()),
    ];
    let devices = devices.map(config::Device::new).to_vec();
    let mut config = Config { devices, ..Config::default() };
    config.set_experiment(config::Experiment::LendPorts, true);
    let ctx = running(&config, DeviceStatus::Ready);
    let button = |dialog: &Control| {
        let b = dialog.find(dev::LEND).unwrap();
        (b.caption().to_string(), b.enabled)
    };
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    for i in [1, 2, 0] {
        select_device(&mut dialog, i);
        d.change(&mut dialog, dev::DEVICE_LIST);
        assert_eq!(button(&dialog), ("&Verleihen".into(), i == 0));
    }
    click(&mut d, &mut dialog, dev::LEND, &fonts);
    assert_eq!(button(&dialog), ("&Zurückholen".into(), true));
    assert!(!config.devices[0].lent);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert!(config.devices[0].lent);
    let detail = "verliehen an desk";
    let view = PortView {
        status: Some(DeviceStatus::Ready),
        text: format!("Bereit - {detail}"),
        detail: detail.into(),
        ..PortView::default()
    };
    d.port_status(&mut dialog, PortId(0), view);
    assert_eq!(device_cells(&dialog, 2)[0], format!("Bereit - Hill, {detail}"));
    click(&mut d, &mut dialog, dev::LEND, &fonts);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert!(!config.devices[0].lent);

    let old = DeviceContext { lends_ports: false, ..ctx };
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, old).unwrap();
    select_device(&mut dialog, 0);
    d.change(&mut dialog, dev::DEVICE_LIST);
    assert_eq!(button(&dialog), ("&Verleihen".into(), false));
}

/// Settings, Advanced, Experiments: lending and the port of another Paxon are offered once the
/// experiment is switched on, and not saved before the settings are applied. Switched off, no
/// device is lent any more, and the ports of other Paxons are gone, also where the device page has
/// not been shown. A core that does not lend has no such switch.
#[test]
fn lending_is_an_experiment() {
    use crate::controls::{checked, set_checked};
    use crate::forms::{experiments::id as exp, extended::id as extended};
    use config::Experiment::LendPorts;
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10093)], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    let offered = |d: &mut SettingsDialog, dialog: &mut Control| {
        let add = shown(click(d, dialog, dev::ADD, &fonts));
        close(d, dialog, &add, DialogResult::Cancel);
        (dialog.find(dev::LEND).unwrap().visible, classes(&add).contains(&"Paxon-Port".into()))
    };
    let turn = |d: &mut SettingsDialog, dialog: &mut Control, on: bool, result| {
        let mut e = shown(click(d, dialog, extended::EXPERIMENTS, &fonts));
        assert_eq!(e.name, exp::FORM);
        let before = checked(&e, exp::LEND_PORTS).unwrap();
        set_checked(&mut e, exp::LEND_PORTS, on);
        close(d, dialog, &e, result);
        before
    };
    assert_eq!(offered(&mut d, &mut dialog), (false, false));
    assert!(!turn(&mut d, &mut dialog, true, DialogResult::Cancel));
    assert_eq!(offered(&mut d, &mut dialog), (false, false));
    assert!(!turn(&mut d, &mut dialog, true, DialogResult::Ok));
    assert_eq!(offered(&mut d, &mut dialog), (true, true));
    assert!(!config.experiment(LendPorts));
    click(&mut d, &mut dialog, dev::LEND, &fonts);
    d.apply(&mut dialog, &mut config);
    assert!(config.experiment(LendPorts) && config.devices[0].lent);

    let paxon = config::Device::new(config::DeviceKind::Paxon(Default::default()));
    config.devices.insert(0, paxon);
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    assert!(turn(&mut d, &mut dialog, false, DialogResult::Ok));
    assert!(config.devices[1].lent);
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(ops, [DeviceOp::Remove { port: PortId(0) }]);
    assert!(!config.experiment(LendPorts) && !config.devices[0].lent);
    assert_eq!((config.devices.len(), device_rows(&dialog)), (1, 1));
    assert_eq!(offered(&mut d, &mut dialog), (false, false));

    let old = DeviceContext { lends_ports: false, ..ctx };
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, old).unwrap();
    let e = shown(click(&mut d, &mut dialog, extended::EXPERIMENTS, &fonts));
    assert!(!e.find(exp::LEND_PORTS).unwrap().enabled);
}

/// An extension with settings of every kind.
fn example() -> paxcore::ExtensionInfo {
    let text = r#"
        id = "example"
        name = "Example modem"
        version = "1.0.0"
        interface = 1
        kind = "modem"
        text = { de = "Ein Beispiel.", en = "An example." }
        [[setting]]
        key = "speed"
        type = "choice"
        default = "slow"
        label = { de = "Tempo", en = "Speed" }
        choice = [
            { value = "slow", label = { de = "langsam", en = "slow" } },
            { value = "fast", label = { de = "schnell", en = "fast" }, hint = { de = "Braucht viel.", en = "Needs much." } },
        ]
        [[setting]]
        key = "tries"
        type = "number"
        default = "10"
        min = 1
        max = 20
        label = { de = "Versuche", en = "Tries" }
        [[setting]]
        key = "loud"
        type = "switch"
        default = "no"
        label = { de = "Laut", en = "Loud" }
    "#;
    let description = paxon_addon::description::Description::parse(text).unwrap();
    let (id, fault) = ("example".into(), String::new());
    paxcore::ExtensionInfo { id, description: Some(description), fault }
}

/// The extensions the core has are offered by their names, each with its own settings. A core
/// without any offers none.
#[test]
fn extensions_are_offered_as_devices() {
    use crate::controls::{set_selected, set_text, text};
    use crate::forms::addon_device::id as addon;
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10093)], ..Config::default() };
    let broken = "kein Programm";
    let extensions = vec![
        paxcore::ExtensionInfo { id: "broken".into(), description: None, fault: broken.into() },
        example(),
    ];
    let hardware = paxcore::Hardware { extensions, ..Default::default() };
    let context = |c: &Config| DeviceContext {
        hardware: hardware.clone(),
        ..running(c, DeviceStatus::Ready)
    };
    let offered = |d: &mut SettingsDialog, dialog: &mut Control| {
        let add = shown(click(d, dialog, dev::ADD, &fonts));
        let names = classes(&add);
        (add, names)
    };
    let bare = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, bare).unwrap();
    let without = offered(&mut d, &mut dialog).1;
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, context(&config)).unwrap();
    let (mut add, with) = offered(&mut d, &mut dialog);
    let more: Vec<&str> =
        with.iter().map(String::as_str).filter(|n| !without.iter().any(|w| w == n)).collect();
    assert_eq!((more, with.len()), (vec!["broken", "Example modem"], without.len() + 2));

    // a new one, with its settings
    let place = with.iter().position(|n| n == "Example modem");
    set_selected(&mut add, add_dev::KINDS, place);
    d.modal_event(&mut add, &Event::Change(add_dev::KINDS.into()));
    let about = text(&add, add_dev::ABOUT);
    assert_eq!(about.as_deref(), Some("Ein Beispiel. (Example modem 1.0.0)"));
    let mut props = shown(close_reply(&mut d, &mut dialog, &add, DialogResult::Ok));
    assert_eq!(props.name, addon::FORM);
    assert_eq!(text(&props, addon::LEVEL).as_deref(), Some("50"));
    let says = |c: &Control, name: &str| c.find(name).unwrap().caption().to_string();
    assert_eq!(says(&props, addon::TEXT), "Ein Beispiel. (Example modem 1.0.0)");
    let [speed, tries, loud, none, ..] = addon::SETTINGS;
    let seen = |c: &Control, name: &str| c.find(name).unwrap().visible;
    assert!(seen(&props, speed.choice) && !seen(&props, speed.edit) && !seen(&props, speed.switch));
    assert!(seen(&props, tries.edit) && seen(&props, tries.label) && !seen(&props, tries.choice));
    assert!(seen(&props, loud.switch) && !seen(&props, loud.label) && !seen(&props, none.label));
    assert_eq!(
        (says(&props, speed.label), says(&props, loud.switch)),
        ("Tempo:".into(), "Laut".into())
    );
    assert_eq!(says(&props, addon::ADDON_HINT), "");
    set_selected(&mut props, speed.choice, Some(1));
    d.modal_event(&mut props, &Event::Change(speed.choice.into()));
    assert_eq!(says(&props, addon::ADDON_HINT), "Braucht viel.");
    set_text(&mut props, tries.edit, "99");
    set_text(&mut props, addon::LEVEL, "30");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    let ops = d.apply(&mut dialog, &mut config);
    assert_eq!(ops, [DeviceOp::Start { port: PortId(1), index: 1 }]);
    let config::DeviceKind::Addon(v) = &config.devices[1].kind else { panic!() };
    assert_eq!((v.extension.as_str(), v.level), ("example", 30));
    // (what is as the extension has it is not stored)
    let stored: Vec<_> = v.values.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(stored, [("speed", "fast"), ("tries", "20")]);

    // one that is not there any more keeps its settings
    let mut other = config.clone();
    let config::DeviceKind::Addon(v) = &mut other.devices[1].kind else { panic!() };
    v.extension = "gone".into();
    let before = v.values.clone();
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &other, context(&other)).unwrap();
    select_device(&mut dialog, 1);
    let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(says(&props, addon::TEXT), "Die Erweiterung ist nicht vorhanden: gone");
    assert!(!seen(&props, speed.choice));
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut other);
    let config::DeviceKind::Addon(v) = &other.devices[1].kind else { panic!() };
    assert_eq!((v.extension.as_str(), &v.values), ("gone", &before));
}

/// The port of another Paxon: its access line and the port there; another one starts the device
/// anew, a new name does not.
#[test]
fn paxon_port_properties() {
    use crate::controls::{caption, set_text, text};
    use crate::forms::paxon_device::id as port;
    let fonts = crate::resources::fonts();
    let device = config::Device::new(config::DeviceKind::Paxon(Default::default()));
    let mut config = Config { devices: vec![device], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_cells(&dialog, 0), ["Paxon-Port"]);
    assert_eq!(device_cells(&dialog, 1), ["-"]);
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(props.name, port::FORM);
    set_text(&mut props, port::ACCESS, " paxon://connect?name=a ");
    let told = crate::device_page::show_other_ports;
    told(&mut props, &[], "nicht erreichbar");
    assert_eq!(caption(&props, port::ANSWER).unwrap(), "nicht erreichbar");
    told(&mut props, &[], "");
    assert_eq!(caption(&props, port::ANSWER).unwrap(), "Dort ist kein Port verliehen.");
    let lent = |id: &str, by: &str| {
        let (id, by) = (id.to_string(), by.to_string());
        paxcore::LentPort { name: id.clone(), id, by }
    };
    told(&mut props, &[lent("KISS:COM3:0", "desk"), lent("AXUDP10093 Hill", "")], "");
    let there = "Dort verliehen: KISS:COM3:0 (an desk), AXUDP10093 Hill";
    assert_eq!(caption(&props, port::ANSWER).unwrap(), there);
    assert_eq!(text(&props, port::PORT).as_deref(), Some("AXUDP10093 Hill"));
    // what is entered stays
    set_text(&mut props, port::PORT, "KISS:COM4:0");
    told(&mut props, &[lent("KISS:COM3:0", "")], "");
    assert_eq!(text(&props, port::PORT).as_deref(), Some("KISS:COM4:0"));
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    let anew =
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }];
    assert_eq!(d.apply(&mut dialog, &mut config), anew);
    assert_eq!(device_cells(&dialog, 1), ["KISS:COM4:0"]);
    let config::DeviceKind::Paxon(p) = &config.devices[0].kind else { panic!("port") };
    assert_eq!((&p.access[..], &p.port[..]), ("paxon://connect?name=a", "KISS:COM4:0"));

    let ready = PortView { status: Some(DeviceStatus::Ready), ..PortView::default() };
    d.port_status(&mut dialog, PortId(0), ready);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    set_text(&mut props, port::NAME, "Berg");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(device_cells(&dialog, 2), ["Bereit - Berg"]);
}

/// An AXIP device: its address and name as those of an AXUDP device, without ports; a new
/// address restarts it, a new keepalive and a new name do not.
#[test]
fn axip_properties() {
    use crate::forms::axip_device::id as axip;
    let fonts = crate::resources::fonts();
    let device = |host: &str| {
        let host = host.into();
        config::Device::new(config::DeviceKind::Axip(config::AxipSettings {
            host,
            ..Default::default()
        }))
    };
    let mut config = Config { devices: vec![device("44.1.2.3"), device("")], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_cells(&dialog, 1), ["44.1.2.3", "-"]);
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(props.name, axip::FORM);
    assert_eq!(crate::controls::text(&props, axip::HOST).as_deref(), Some("44.1.2.3"));
    assert_eq!(crate::controls::text(&props, axip::KEEPALIVE).as_deref(), Some("0"));
    crate::controls::set_text(&mut props, axip::KEEPALIVE, "100000");
    crate::controls::set_text(&mut props, axip::NAME, " Nord ");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    let seconds = devices::axip::MAX_KEEPALIVE;
    let set = DeviceOp::SetKeepalive { port: PortId(0), seconds };
    assert_eq!(d.apply(&mut dialog, &mut config), [set]);
    assert_eq!(device_cells(&dialog, 2), ["Bereit - Nord", "Bereit"]);

    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_text(&mut props, axip::HOST, " db0xyz.de ");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
    let config::DeviceKind::Axip(a) = &config.devices[0].kind else { panic!("AXIP") };
    assert_eq!((a.host.as_str(), a.name.as_str(), a.keepalive), ("db0xyz.de", "Nord", seconds));
}

/// A transceiver on another frequency or with another TXDELAY goes on running; another serial
/// port opens it again. A core of before opens it again for every change.
#[test]
fn a_transceiver_is_tuned_without_a_restart() {
    use crate::forms::pr430_device::id as pr430;
    let fonts = crate::resources::fonts();
    let settings = config::Pr430Settings { port: "COM3".into(), mode: 2, ..Default::default() };
    let device = config::Device::new(config::DeviceKind::Pr430(settings));
    let restart =
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }];
    for tunes_radios in [true, false] {
        let mut config = Config { devices: vec![device.clone()], ..Config::default() };
        let ctx = DeviceContext { tunes_radios, ..running(&config, DeviceStatus::Ready) };
        let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
        select_device(&mut dialog, 0);
        let mut enter = |d: &mut SettingsDialog, config: &mut Config, name: &str, text: &str| {
            let mut props = shown(click(d, &mut dialog, dev::PROPERTIES, &fonts));
            crate::controls::set_text(&mut props, name, text);
            close(d, &mut dialog, &props, DialogResult::Ok);
            d.apply(&mut dialog, config)
        };
        let ops = enter(&mut d, &mut config, pr430::FREQUENCY, "438.300");
        let radio = config::RadioSetting { frequency: 438_300_000, mode: 2, ..Default::default() };
        if tunes_radios {
            assert_eq!(ops, [DeviceOp::SetRadio { port: PortId(0), radio }]);
        } else {
            assert_eq!(ops, restart);
            continue;
        }
        assert_eq!(config.devices[0].kind.radio(), Some(radio));
        let ops = enter(&mut d, &mut config, pr430::TX_DELAY, "20");
        let access = config.devices[0].kind.channel_access().unwrap();
        assert_eq!(access.tx_delay, 20);
        assert_eq!(ops, [DeviceOp::SetAccess { port: PortId(0), access }]);
        assert_eq!(enter(&mut d, &mut config, pr430::PORT, "COM4"), restart);
    }
}

/// A KISS TNC takes another channel access while its port runs; another baud rate opens it again.
/// A core of before opens it again for every change.
#[test]
fn a_tnc_takes_another_channel_access_without_a_restart() {
    use crate::forms::tnc_device::id as tnc;
    let fonts = crate::resources::fonts();
    let settings = config::TncSettings { port: "COM3".into(), ..Default::default() };
    let device = config::Device::new(config::DeviceKind::Kiss(settings));
    let restart =
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }];
    for sets_access in [true, false] {
        let mut config = Config { devices: vec![device.clone()], ..Config::default() };
        let ctx = DeviceContext { sets_access, ..running(&config, DeviceStatus::Ready) };
        let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
        select_device(&mut dialog, 0);
        let mut enter = |d: &mut SettingsDialog, config: &mut Config, name: &str, text: &str| {
            let mut props = shown(click(d, &mut dialog, dev::PROPERTIES, &fonts));
            crate::controls::set_text(&mut props, name, text);
            close(d, &mut dialog, &props, DialogResult::Ok);
            d.apply(&mut dialog, config)
        };
        let ops = enter(&mut d, &mut config, tnc::TX_TAIL, "1");
        let access = config.devices[0].kind.channel_access().unwrap();
        assert_eq!((access.tx_delay, access.tx_tail), (25, 1));
        if sets_access {
            assert_eq!(ops, [DeviceOp::SetAccess { port: PortId(0), access }]);
        } else {
            assert_eq!(ops, restart);
        }
        assert_eq!(enter(&mut d, &mut config, tnc::PORT, "COM4"), restart);
    }
}

/// The transmit level of a soundmodem goes to the one that runs; another sound card opens it
/// again.
#[test]
fn a_soundmodem_takes_another_level_without_a_restart() {
    use crate::forms::soundmodem_device::id as modem;
    let fonts = crate::resources::fonts();
    let device = config::Device::new(config::DeviceKind::Soundmodem(Default::default()));
    let mut config = Config { devices: vec![device], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut enter = |d: &mut SettingsDialog, config: &mut Config, name: &str, text: &str| {
        let mut props = shown(click(d, &mut dialog, dev::PROPERTIES, &fonts));
        crate::controls::set_text(&mut props, name, text);
        close(d, &mut dialog, &props, DialogResult::Ok);
        d.apply(&mut dialog, config)
    };
    let ops = enter(&mut d, &mut config, modem::LEVEL, "35");
    let access = config.devices[0].kind.channel_access().unwrap();
    assert_eq!(access.level, 35);
    assert_eq!(ops, [DeviceOp::SetAccess { port: PortId(0), access }]);
    let ops = enter(&mut d, &mut config, modem::GPIO, "4");
    assert!(matches!(ops[..], [DeviceOp::Remove { .. }, DeviceOp::Start { .. }]), "{ops:?}");
}

/// A TNC with IPKISS: over AXIP the ports are not to be set; every change but one of AX.25
/// restarts the device, which has its parameters from the start.
#[test]
fn ipkiss_properties() {
    use crate::forms::ipkiss_device::id as ipkiss;
    let fonts = crate::resources::fonts();
    let device = |host: &str| {
        let host = host.into();
        config::Device::new(config::DeviceKind::Ipkiss(config::IpkissSettings {
            host,
            ..Default::default()
        }))
    };
    let devices = vec![device("192.168.44.4"), device("")];
    let mut config = Config { devices, ..Config::default() };
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    assert_eq!(device_cells(&dialog, 1), ["192.168.44.4", "-"]);
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(props.name, ipkiss::FORM);
    let enabled = |p: &Control| p.find(ipkiss::REMOTE_PORT).unwrap().enabled;
    assert!(enabled(&props));
    assert_eq!(crate::controls::text(&props, ipkiss::LOCAL_PORT).as_deref(), Some("93"));
    crate::controls::set_selected(&mut props, ipkiss::TRANSPORT, Some(1));
    crate::device_page::ipkiss_transport_changed(&mut props);
    assert!(!enabled(&props));
    crate::controls::set_text(&mut props, ipkiss::HOST, " 192.168.44.5 ");
    crate::controls::set_text(&mut props, ipkiss::TX_DELAY, "300");
    crate::controls::set_checked(&mut props, ipkiss::CRC, false);
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
    let config::DeviceKind::Ipkiss(i) = &config.devices[0].kind else { panic!("IPKISS") };
    let wanted = config::IpkissSettings {
        host: "192.168.44.5".into(),
        axip: true,
        crc: false,
        tx_delay: 255,
        ..Default::default()
    };
    assert_eq!(*i, wanted);
}

/// The numbers of the device dialogs follow one rule (`controls::read_number`): a field that
/// holds no number keeps the old value, a number out of range is limited; the fields take
/// digits only.
#[test]
fn device_numbers_keep_the_old_value_or_are_limited() {
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10094)], ..Config::default() };
    let old = axudp_of(&config, 0);
    assert_ne!(old.local_port, u32::from(devices::axudp::DEFAULT_PORT));
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    for name in [axudp::REMOTE_PORT, axudp::LOCAL_PORT, axudp::KEEPALIVE, axudp::MAX_FRAME] {
        let Kind::Edit(e) = &props.find(name).unwrap().kind else { panic!("{name}") };
        assert!(e.numbers_only, "{name}");
    }
    let Kind::Edit(e) = &props.find(axudp::HOST).unwrap().kind else { panic!("host") };
    assert!(!e.numbers_only);
    crate::controls::set_text(&mut props, axudp::LOCAL_PORT, "");
    crate::controls::set_text(&mut props, axudp::REMOTE_PORT, "x");
    crate::controls::set_text(&mut props, axudp::KEEPALIVE, "");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    assert_eq!(axudp_of(&config, 0), old);

    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_text(&mut props, axudp::LOCAL_PORT, "0");
    crate::controls::set_text(&mut props, axudp::REMOTE_PORT, "70000");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    let a = axudp_of(&config, 0);
    assert_eq!((a.local_port, a.remote_port), (1, 65535));

    // the fields of a TNC
    let tnc = FORMS.load(crate::forms::tnc_device::id::FORM, &fonts).unwrap();
    use crate::forms::tnc_device::id as tnc_id;
    for name in [tnc_id::TX_DELAY, tnc_id::TX_TAIL, tnc_id::KISS_PORT, tnc_id::MAX_LINKS] {
        let Kind::Edit(e) = &tnc.find(name).unwrap().kind else { panic!("{name}") };
        assert!(e.numbers_only, "{name}");
    }
}

/// A 6PACK device has the number of its TNC in the ring where KISS has its port, 0..6.
#[test]
fn sixpack_tnc_number() {
    use crate::forms::tnc_device::id as tnc_id;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Sixpack(tnc))];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    let visible = |props: &Control, name: &str| props.find(name).unwrap().visible;
    assert!(visible(&props, tnc_id::KISS_PORT));
    assert!(visible(&props, tnc_id::KISS_PORT_LABEL));
    assert!(!visible(&props, tnc_id::TX_TAIL));
    assert!(!visible(&props, tnc_id::SEND_PARAMS));
    let label = props.find(tnc_id::KISS_PORT_LABEL).unwrap().caption();
    assert_eq!(label, i18n::tr!(i18n::form::tnc_device::TNC_NUMBER_LABEL));
    crate::controls::set_text(&mut props, tnc_id::KISS_PORT, "9");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    let config::DeviceKind::Sixpack(t) = &config.devices[0].kind else { panic!("6PACK") };
    assert_eq!(t.kiss_port, 6);
}

/// An SRP device has the port of its ring where KISS has its port, 0..15, and a TX tail; its
/// parameters always go to the TNC.
#[test]
fn srp_ring_port() {
    use crate::forms::tnc_device::id as tnc_id;
    use widgets::widget::Kind;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Srp(tnc))];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    let visible = |name: &str| props.find(name).unwrap().visible;
    assert!(visible(tnc_id::KISS_PORT) && visible(tnc_id::KISS_PORT_LABEL));
    assert!(visible(tnc_id::TX_TAIL) && visible(tnc_id::RTS_CTS));
    assert!(!visible(tnc_id::SEND_PARAMS) && !visible(tnc_id::CHECKSUM));
    let label = props.find(tnc_id::KISS_PORT_LABEL).unwrap().caption();
    assert_eq!(label, i18n::tr!(i18n::form::tnc_device::RING_PORT_LABEL));
    if let Some(out) = std::env::var_os("PAXON_TEST_PNG") {
        let out = std::path::Path::new(&out);
        props.render(&fonts).save_png(out.join("srp.png")).unwrap();
        let mut page = props.clone();
        if let Some(Kind::Tabs(t)) = page.find_mut(tnc_id::PAGES).map(|c| &mut c.kind) {
            t.active_page = tnc_id::KISS_PAGE.into();
        }
        page.render(&fonts).save_png(out.join("srp-lines.png")).unwrap();
    }
    // the lines that switch the ring on: a template without the data band and rate of a radio
    assert!(matches!(&props.find(tnc_id::KISS_PAGE).unwrap().kind,
        Kind::TabPage(p) if p.tab_visible));
    assert!(!props.find(tnc_id::DATA_BAND).unwrap().visible);
    d.modal_event(&mut props, &Event::Click(tnc_id::FILL_IN.into()));
    crate::controls::set_text(&mut props, tnc_id::KISS_PORT, "99");
    crate::controls::set_text(&mut props, tnc_id::TX_TAIL, "7");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    let config::DeviceKind::Srp(t) = &config.devices[0].kind else { panic!("SRP") };
    assert_eq!((t.kiss_port, t.tx_tail), (15, 7));
    assert!(t.kiss_init == ["@K"] && t.kiss_leave && t.kiss_exit.is_empty());
}

/// The checksum of a KISS TNC is chosen in its dialog; a port its mark leaves no room for has
/// none.
#[test]
fn kiss_checksum_in_the_dialog() {
    use crate::forms::tnc_device::id as tnc_id;
    use config::KissChecksum;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    for (choice, port, checksum) in
        [(1, "3", KissChecksum::Smack), (2, "0", KissChecksum::Rmnc), (1, "8", KissChecksum::None)]
    {
        select_device(&mut dialog, 0);
        let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
        assert!(props.find(tnc_id::CHECKSUM).unwrap().visible);
        crate::controls::set_selected(&mut props, tnc_id::CHECKSUM, Some(choice));
        crate::controls::set_text(&mut props, tnc_id::KISS_PORT, port);
        close(&mut d, &mut dialog, &props, DialogResult::Ok);
        d.apply(&mut dialog, &mut config);
        let config::DeviceKind::Kiss(t) = &config.devices[0].kind else { panic!("KISS") };
        assert_eq!(t.kiss_checksum, checksum, "port {port}");
    }
}

/// ACKMODE of a KISS TNC is switched on in its dialog, and is out of reach with a checksum.
#[test]
fn kiss_ackmode_in_the_dialog() {
    use crate::forms::tnc_device::id as tnc_id;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    for (checksum, ack) in [(0, true), (1, false)] {
        select_device(&mut dialog, 0);
        let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
        assert!(props.find(tnc_id::ACK).unwrap().visible);
        crate::controls::set_checked(&mut props, tnc_id::ACK, true);
        crate::controls::set_selected(&mut props, tnc_id::CHECKSUM, Some(checksum));
        d.modal_event(&mut props, &Event::Change(tnc_id::CHECKSUM.into()));
        assert_eq!(props.find(tnc_id::ACK).unwrap().enabled, ack);
        close(&mut d, &mut dialog, &props, DialogResult::Ok);
        d.apply(&mut dialog, &mut config);
        let config::DeviceKind::Kiss(t) = &config.devices[0].kind else { panic!("KISS") };
        assert_eq!(t.kiss_ack, ack);
    }
}

/// The ports of an SRP ring are devices on one serial port, which has one baud rate: a new
/// device takes that of the others with the port, and the next port of the ring; a change of one
/// is one of all.
#[test]
fn devices_on_one_serial_port_share_its_baud_rate() {
    use crate::forms::add_device::id as add_dev;
    use crate::forms::tnc_device::id as tnc_id;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = |port: &str| config::TncSettings {
        port: port.into(),
        baudrate: 115200,
        rts_cts: true,
        ..Default::default()
    };
    config.devices = vec![
        config::Device::new(config::DeviceKind::Srp(tnc("COM3"))),
        config::Device::new(config::DeviceKind::Kiss(tnc("COM4"))),
    ];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let lines = |c: &Config| -> Vec<(String, u32, bool, u32)> {
        let of = |d: &config::Device| match &d.kind {
            config::DeviceKind::Srp(t) | config::DeviceKind::Kiss(t) => {
                (t.port.clone(), t.baudrate, t.rts_cts, t.kiss_port)
            }
            _ => unreachable!(),
        };
        c.devices.iter().map(of).collect()
    };
    let line = |port: &str, rate, rts, n| (port.to_string(), rate, rts, n);

    // the second port of the ring
    let mut add = shown(click(&mut d, &mut dialog, dev::ADD, &fonts));
    let srp = crate::controls::items(&add, add_dev::KINDS).iter().position(|k| k == "SRP");
    crate::controls::set_selected(&mut add, add_dev::KINDS, srp);
    let mut props = shown(close_reply(&mut d, &mut dialog, &add, DialogResult::Ok));
    let text = |f: &Control, name| crate::controls::text(f, name).unwrap();
    assert_eq!(text(&props, tnc_id::BAUD_RATE), "19200");
    crate::controls::set_text(&mut props, tnc_id::PORT, "com3");
    d.modal_event(&mut props, &Event::Change(tnc_id::PORT.into()));
    assert_eq!(text(&props, tnc_id::BAUD_RATE), "115200");
    assert_eq!(crate::controls::checked(&props, tnc_id::RTS_CTS), Some(true));
    assert_eq!(text(&props, tnc_id::KISS_PORT), "1");
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    let (first, kiss) = (line("COM3", 115200, true, 0), line("COM4", 115200, true, 0));
    let second = |rate, rts| line("COM3", rate, rts, 1);
    assert_eq!(lines(&config), [first, kiss.clone(), second(115200, true)]);

    // another rate for one of them is one for both; the device on another port keeps its own
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_text(&mut props, tnc_id::BAUD_RATE, "38400");
    crate::controls::set_checked(&mut props, tnc_id::RTS_CTS, false);
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    assert_eq!(lines(&config), [line("COM3", 38400, false, 0), kiss, second(38400, false)]);
}

/// An unchanged dialog of a device whose baud rate differs from that of the others on its serial
/// port leaves the others alone.
#[test]
fn an_unchanged_device_does_not_change_the_others_on_its_port() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let srp = |baudrate, kiss_port| {
        let t =
            config::TncSettings { port: "COM3".into(), baudrate, kiss_port, ..Default::default() };
        config::Device::new(config::DeviceKind::Srp(t))
    };
    config.devices = vec![srp(115200, 0), srp(19200, 1)];
    let before = config.devices.clone();
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 1);
    let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    d.apply(&mut dialog, &mut config);
    assert_eq!(config.devices, before);
}

/// The templates fill in the lines that switch a KISS TNC into KISS; they are kept, and the
/// device starts again with them. Other TNCs have no such page.
#[test]
fn kiss_templates_in_the_dialog() {
    use crate::forms::tnc_device::id as tnc_id;
    use widgets::widget::Kind;
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let tnc = config::TncSettings { port: "COM3".into(), ..Default::default() };
    config.devices = vec![
        config::Device::new(config::DeviceKind::Kiss(tnc.clone())),
        config::Device::new(config::DeviceKind::Sixpack(tnc)),
    ];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let page_shows = |props: &Control| match &props.find(tnc_id::KISS_PAGE).unwrap().kind {
        Kind::TabPage(p) => p.tab_visible,
        _ => false,
    };
    select_device(&mut dialog, 1);
    let props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert!(!page_shows(&props));
    close(&mut d, &mut dialog, &props, DialogResult::Cancel);

    for (template, band, rate, lines) in [
        (0, 0, 0, &["KISS ON", "RESTART"][..]),
        (1, 0, 0, &["^$1B@K"][..]),
        (2, 0, 0, &["TN 2,0", "", "", "HB 1200", "KISS ON", "RESTART"][..]),
        (3, 1, 1, &["TN 2,1", "^$C0^$06^$26^$C0"][..]),
        (4, 0, 1, &["XFLOW OFF", "HB 9600", "KISS ON", "RESTART"][..]),
    ] {
        select_device(&mut dialog, 0);
        let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
        assert!(page_shows(&props));
        for (name, i) in
            [(tnc_id::TEMPLATE, template), (tnc_id::DATA_BAND, band), (tnc_id::AIR_RATE, rate)]
        {
            crate::controls::set_selected(&mut props, name, Some(i));
        }
        d.modal_event(&mut props, &Event::Change(tnc_id::TEMPLATE.into()));
        assert_eq!(props.find(tnc_id::DATA_BAND).unwrap().enabled, [2, 3].contains(&template));
        assert_eq!(props.find(tnc_id::AIR_RATE).unwrap().enabled, template >= 2);
        d.modal_event(&mut props, &Event::Click(tnc_id::FILL_IN.into()));
        if let Some(out) = std::env::var_os("PAXON_TEST_PNG") {
            if let Some(Kind::Tabs(t)) = props.find_mut(tnc_id::PAGES).map(|c| &mut c.kind) {
                t.active_page = tnc_id::KISS_PAGE.into();
            }
            let file = std::path::Path::new(&out).join(format!("kiss-{template}.png"));
            props.render(&fonts).save_png(file).unwrap();
        }
        close(&mut d, &mut dialog, &props, DialogResult::Ok);
        d.apply(&mut dialog, &mut config);
        let config::DeviceKind::Kiss(t) = &config.devices[0].kind else { panic!("KISS") };
        assert_eq!(t.kiss_init, lines);
        assert!(t.kiss_leave && t.kiss_exit.is_empty());
    }
}

/// New init and deinit commands of a running hostmode TNC go to it, nothing restarts.
#[test]
fn hostmode_init_commands() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    config.devices = vec![config::Device::new(config::DeviceKind::HostmodeSerial(
        config::HostmodeSerialSettings {
            port: "COM3".into(),
            baudrate: 9600,
            init: vec!["T 25".into()],
            ..Default::default()
        },
    ))];
    let ctx = running(&config, DeviceStatus::Ready);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    select_device(&mut dialog, 0);
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    assert_eq!(crate::controls::memo_lines(&props, hostmode::INIT), ["T 25"]);
    // Windows lists COM1…COM255, other systems the port names with the current one
    let port = crate::controls::combo_text(&props, hostmode::PORT);
    let config::DeviceKind::HostmodeSerial(h) = &config.devices[0].kind else { unreachable!() };
    assert_eq!(port, crate::specs::hostmode_port(h));
    if cfg!(windows) {
        assert_eq!(port, "COM3");
    }
    crate::controls::set_memo_lines(&mut props, hostmode::INIT, &["T 30".into(), "O 4".into()]);
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::SetInit { port: PortId(0), lines: vec!["T 30".into(), "O 4".into()] }]
    );
    let mut props = shown(click(&mut d, &mut dialog, dev::PROPERTIES, &fonts));
    crate::controls::set_memo_lines(&mut props, hostmode::DEINIT, &["Y 0".into()]);
    close(&mut d, &mut dialog, &props, DialogResult::Ok);
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::SetDeinit { port: PortId(0), lines: vec!["Y 0".into()] }]
    );
    let config::DeviceKind::HostmodeSerial(h) = &config.devices[0].kind else { panic!() };
    assert_eq!((h.port.as_str(), h.baudrate), ("COM3", 9600));
}

/// Rufzeichen hinzufügen, then Farbe of the received text: both reach the settings.
#[test]
fn callsign_and_colour_dialogs() {
    let fonts = crate::resources::fonts();
    let mut config = Config::default();
    let calls = config.my_calls.len();
    let (mut dialog, mut d) =
        settings_dialog(&FORMS, &fonts, &config, DeviceContext::numbered(0)).unwrap();
    let mut call = shown(click(&mut d, &mut dialog, general::ADD_CALLSIGN, &fonts));
    crate::controls::set_text(&mut call, callsign::CALL, "dg1faz");
    crate::controls::set_checked(&mut call, callsign::SSID_07, true);
    close(&mut d, &mut dialog, &call, DialogResult::Ok);

    let mut colour = shown(click(&mut d, &mut dialog, display::OUTPUT_RECEIVED, &fonts));
    assert_eq!(colour.name, crate::dialogs::COLOR_DIALOG);
    crate::dialogs::color_dialog_show(&mut colour, widgets::color::Rgb::new(10, 20, 30));
    close(&mut d, &mut dialog, &colour, DialogResult::Ok);

    d.apply(&mut dialog, &mut config);
    assert_eq!(config.my_calls.len(), calls + 1);
    let c = config.my_calls.last().unwrap();
    assert_eq!(c.call, "DG1FAZ");
    assert!(c.ssids.contains(&7));
    assert_eq!(config.display.colors.output_received, config::Color::Rgb(10, 20, 30));
}

/// A device that is not ready starts again when the settings are applied.
#[test]
fn a_failed_device_restarts_on_apply() {
    let fonts = crate::resources::fonts();
    let mut config = Config { devices: vec![axudp("10.0.0.1", 10093)], ..Config::default() };
    let ctx = running(&config, DeviceStatus::Error);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx.clone()).unwrap();
    // the device page not shown: OK leaves the devices alone
    assert_eq!(d.apply(&mut dialog, &mut config), []);
    let (mut dialog, mut d) = settings_dialog(&FORMS, &fonts, &config, ctx).unwrap();
    let pc = dialog.find_mut(settings::PAGES).unwrap();
    let tab = pc.children[settings_form::PAGE_DEVICES].name.clone();
    pc.set_active_page(&tab);
    assert!(d.change(&mut dialog, settings::PAGES));
    assert_eq!(
        d.apply(&mut dialog, &mut config),
        [DeviceOp::Remove { port: PortId(0) }, DeviceOp::Start { port: PortId(0), index: 0 }]
    );
}

/// The settings dialog (built-in forms) with the settings.
#[test]
fn settings_dialog_of_the_sources() {
    let forms = Forms::default();
    let fonts = crate::resources::fonts();
    // with the texts form embedded, as the program opens it
    let mut dialog = forms.live_form(settings::FORM, Some(5), &fonts).unwrap();
    let tab = dialog.find(settings::PAGES).unwrap().children[5].name.clone();
    let config = Config::default();
    let mut d = SettingsDialog::new(&config, DeviceContext::numbered(0));
    d.fill(&mut dialog, &config);
    let page = dialog.find(&tab).unwrap();
    // the texts form 6 pixels in, 51 pixels less high than the page (as the forms beside it)
    let group = page.find(texts::TEXTS_GROUP).unwrap();
    assert_eq!((group.rect.x, group.rect.y), (6, 6));
    assert_eq!(group.rect.h, page.rect.h - 51);
    // the memo 19 pixels taller, within its group box
    let memo = group.find(texts::TEXT).unwrap();
    assert!(memo.rect.bottom() < group.rect.h, "{:?} in {:?}", memo.rect, group.rect);
    assert!(!page.find(texts::DEFAULT_TEXT_FIRST).unwrap().visible);
    assert_eq!(dialog.find_list(general::CALLSIGNS).unwrap().rows.len(), config.my_calls.len());
    if let Some(out) = std::env::var_os("PAXON_SETTINGS_PNG") {
        let out = PathBuf::from(out);
        for (i, t) in [(5, texts::FORM), (0, general::FORM), (3, display::FORM)] {
            let tab = dialog.find(settings::PAGES).unwrap().children[i].name.clone();
            dialog.find_mut(settings::PAGES).unwrap().set_active_page(&tab);
            dialog.render(&fonts).save_png(out.join(format!("settings-{t}.png"))).unwrap();
        }
    }
}
