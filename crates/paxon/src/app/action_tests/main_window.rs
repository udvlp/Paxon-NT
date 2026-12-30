//! The main window: its bars, menus, keys, consoles and status bar.

use super::*;

#[test]
fn toolbar_buttons_get_alt_letters() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let alt = |c: char| Some(Shortcut::new(c as u16, Mods { alt: true, ..Mods::default() }));
    let send = r.root(main).find_item(main_win::SEND_BUTTON).unwrap();
    assert_eq!(send.shortcut, alt('N'));
    assert!(send.hint.ends_with("(Alt+N)"), "{:?}", send.hint);
    let connect = r.root(main).find_item(main_win::CONNECT_BUTTON).unwrap();
    assert_eq!(connect.shortcut, alt('V'));
    // no transfer: no progress bar
    assert!(!r.root(main).find(main_win::PROGRESS).unwrap().visible);
}

#[test]
fn the_bars_move_with_the_mouse() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let h = |r: &mut Rig, n: &str| r.root(main).find(n).unwrap().rect.h;
    let heights =
        |r: &mut Rig| (h(r, main_win::OUTPUT), h(r, main_win::INPUT), h(r, main_win::MONITOR));
    let (out, inp, mon) = heights(&mut r);
    let color = |r: &mut Rig, n: &str| r.root(main).find(n).unwrap().color;
    let before = color(&mut r, main_win::INPUT_SPLITTER_BAR);
    // the bar above the input, 20 up
    r.event(main, AppEvent::Control(Event::MouseDown(main_win::INPUT_SPLITTER_BAR.into(), 5, 100)));
    assert_ne!(color(&mut r, main_win::INPUT_SPLITTER_BAR), before);
    r.event(main, AppEvent::Control(Event::MouseMove(main_win::INPUT_SPLITTER_BAR.into(), 5, 80)));
    assert_eq!(heights(&mut r), (out - 20, inp + 20, mon));
    r.event(main, AppEvent::Control(Event::MouseUp(main_win::INPUT_SPLITTER_BAR.into(), 5, 80)));
    assert_eq!(color(&mut r, main_win::INPUT_SPLITTER_BAR), before);
    // the channel bar, 10 down
    let before = color(&mut r, main_win::CHANNEL_SPLITTER_CORNER);
    r.event(
        main,
        AppEvent::Control(Event::MouseDown(main_win::CHANNEL_SPLITTER_CORNER.into(), 5, 200)),
    );
    r.event(
        main,
        AppEvent::Control(Event::MouseMove(main_win::CHANNEL_SPLITTER_CORNER.into(), 5, 210)),
    );
    assert_eq!(heights(&mut r), (out - 10, inp + 20, mon - 10));
    r.event(
        main,
        AppEvent::Control(Event::MouseUp(main_win::CHANNEL_SPLITTER_CORNER.into(), 5, 210)),
    );
    assert_eq!(color(&mut r, main_win::CHANNEL_SPLITTER_CORNER), before);
}

#[test]
fn clear_console_asks_first() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.write_console("Hallo\r\n");
    r.menu(main_win::CLEAR_CONSOLE_ITEM);
    let msg = r.form(msg_box::FORM);
    assert!(r.h.is_modal(msg));
    assert_eq!(r.root(msg).find(msg_box::MESSAGE).unwrap().caption(), "Ausgabefenster löschen?");
    r.close(msg, DialogResult::No);
    let main = r.main;
    let rows = r.root(main).find(&console_name(1)).unwrap().console().unwrap().rows;
    let text = |r: &mut Rig| {
        (0..rows)
            .map(|y| r.root(main).find(&console_name(1)).unwrap().console().unwrap().line(y))
            .collect::<String>()
    };
    assert!(text(&mut r).contains("Hallo"));
    r.menu(main_win::CLEAR_CONSOLE_ITEM);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(!text(&mut r).contains("Hallo"));
    // and the core's journal of it
    assert!(r.core.take_sent().contains(&Command::ClearJournal { channel: ch(1) }));
}

#[test]
fn a_dialog_that_panics_is_closed() {
    struct Panics;
    impl crate::app::dialogs::Dialog for Panics {
        fn event(
            &mut self,
            _: &mut App,
            _: &Forms,
            _: &mut widgets::window::Context,
            _: &Event,
        ) -> Flow {
            panic!("a fault of the dialog");
        }
    }
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::LANGUAGE_ITEM);
    let lang = r.form(languages::FORM);
    r.app.dialogs.open.insert(lang, Box::new(Panics));
    let click = AppEvent::Control(Event::Click(languages::OK.into()));
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.event(lang, click)));
    assert!(caught.is_err());
    // the program goes on (`crash::guard`), and the next event carries out the close: no
    // window is left open without its dialog
    let main = r.form(main_win::FORM);
    r.event(main, AppEvent::Activated);
    assert_eq!(r.h.find(languages::FORM), None);
    assert!(r.app.dialogs.open.is_empty());
}

#[test]
fn website_language_and_toolbar_text() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::WEBSITE_ITEM);
    r.menu(main_win::HANDBOOK_ITEM);
    assert_eq!(r.calls.borrow().urls, ["https://paxon.app", "https://paxon.app/hb/de/index"]);
    // a web address clicked in a console opens in the browser
    let main = r.form(main_win::FORM);
    let link = Event::OpenLink(console_name(1).into(), "http://www.darc.de".into());
    assert_eq!(r.event(main, AppEvent::Control(link)), Flow::Continue);
    assert_eq!(r.calls.borrow().urls.last().map(String::as_str), Some("http://www.darc.de"));

    r.menu(main_win::TOOLBAR_NO_TEXT_ITEM);
    assert_eq!(r.app.config.display.toolbar_text, config::ToolbarText::None);
    assert_eq!(r.action(main_win::TOOLBAR_NO_TEXT, "Checked"), Some(true));
    assert_eq!(r.action(main_win::TOOLBAR_TEXT_RIGHT, "Checked"), Some(false));

    r.menu(main_win::LANGUAGE_ITEM);
    let lang = r.form(languages::FORM);
    assert_eq!(r.root(lang).find_list(languages::LANGUAGE_LIST).unwrap().rows.len(), 7);
    // the current language is selected and OK takes it at once
    assert!(r.root(lang).find(languages::OK).unwrap().enabled);
    // not closed without a language
    widgets::lists::select_row(r.root(lang).find_list_mut(languages::LANGUAGE_LIST).unwrap(), None);
    r.close(lang, DialogResult::Cancel);
    r.event(lang, AppEvent::Control(Event::DoubleClick(languages::LANGUAGE_LIST.into())));
    assert_eq!(r.form(languages::FORM), lang);
    widgets::lists::select_row(
        r.root(lang).find_list_mut(languages::LANGUAGE_LIST).unwrap(),
        Some(1),
    );
    r.close(lang, DialogResult::Ok);
    assert_eq!(r.app.config.general.language, "EN");
    assert_eq!(r.app.config.display.language, "");
    // at once, without a restart
    assert_eq!(r.h.names(), vec![main_win::FORM.to_string()]);
    assert_eq!(i18n::language(), i18n::Language::English);
}

#[test]
fn info_closes_on_a_click_and_moves_from_its_top() {
    use widgets::input::MouseButton::{Left, Right};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::INFO_ITEM);
    let info = r.form(info::FORM);
    // pressed in the top strip: moves, released it stays
    r.event(info, AppEvent::MouseDown(Left, 100, 5));
    r.event(info, AppEvent::MouseUp(Left, 100, 5));
    assert!(r.h.find(info::FORM).is_some());
    // the right button does nothing
    r.event(info, AppEvent::MouseDown(Right, 100, 100));
    r.event(info, AppEvent::MouseUp(Right, 100, 100));
    assert!(r.h.find(info::FORM).is_some());
    // released outside: stays
    r.event(info, AppEvent::MouseDown(Left, 100, 100));
    r.event(info, AppEvent::MouseUp(Left, 1000, 100));
    assert!(r.h.find(info::FORM).is_some());
    r.event(info, AppEvent::MouseDown(Left, 100, 100));
    r.event(info, AppEvent::MouseUp(Left, 100, 100));
    assert!(r.h.find(info::FORM).is_none());
}

/// The filter of the monitor in the settings: the channels of the devices to choose from, the
/// status bar tells of it; a core of before has none.
#[test]
fn the_filter_of_the_monitor() {
    use crate::forms::monitor::id as monitor;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: "AXUDP DB0ABC".into(),
            id: "AXUDP1".into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    });
    r.app.config.monitor.filter_port = "GONE".into();
    r.menu(main_win::SETTINGS_ITEM);
    let id = r.h.find(settings::FORM).unwrap();
    let form = r.h.get(id).unwrap();
    let items = crate::controls::items(form, monitor::FILTER_CHANNEL);
    assert_eq!(items, ["Alle Kanäle", "AXUDP DB0ABC", "GONE"]);
    assert_eq!(crate::controls::selected(form, monitor::FILTER_CHANNEL), Some(2));
    crate::controls::set_selected(form, monitor::FILTER_CHANNEL, Some(1));
    crate::controls::set_text(form, monitor::FILTER_CALLS, "  db0abc  dg1* ");
    r.core.take_sent();
    r.click(id, settings::OK);
    let m = &r.app.config.monitor;
    assert_eq!((m.filter_calls.as_str(), m.filter_port.as_str()), ("DB0ABC DG1*", "AXUDP1"));
    let core = r.core.take_sent().into_iter().find_map(|c| match c {
        Command::Settings { settings: s } => Some((s.monitor_calls, s.monitor_radio)),
        _ => None,
    });
    assert_eq!(core, Some(("DB0ABC DG1*".into(), "AXUDP1".into())));
    // (channel 1 is the active one)
    assert_eq!(r.panel(1), "");
    r.app.model.active = 0;
    let main = r.main;
    let shown = |r: &mut Rig| {
        r.app.status_update(r.h.get(main).unwrap());
        r.panel(1)
    };
    assert_eq!(shown(&mut r), "Filter: DB0ABC DG1*, AXUDP DB0ABC");
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(shown(&mut r), "");
    r.menu(main_win::SETTINGS_ITEM);
    let id = r.h.find(settings::FORM).unwrap();
    let form = r.h.get(id).unwrap();
    assert!(!form.find(monitor::FILTER_CALLS).unwrap().enabled);
    assert!(!form.find(monitor::FILTER_CHANNEL).unwrap().enabled);
}

/// File › Record monitor: the frames of the core go into a pcapng file, each radio channel an
/// interface with its name, until the item is clicked again.
#[test]
fn the_monitor_is_recorded() {
    use paxcore::RecordedFrame;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let (main, dir) = (r.main, temp_dir("record"));
    let asked = |r: &Rig| {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::Frames { request, after } => Some((request, after)),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(paxcore::PortInfo {
            name: "AXUDP DB0ABC".into(),
            id: "X".into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    });
    // the dialog cancelled
    r.menu(main_win::RECORD_MONITOR_ITEM);
    assert_eq!(r.action(main_win::RECORD_MONITOR, "Checked"), Some(false));
    let name = r.calls.borrow().save_names[0].clone();
    assert!(name.starts_with("Monitor 20") && name.ends_with(".pcapng"), "{name}");
    assert!(asked(&r).is_empty());

    r.calls.borrow_mut().save = Some(dir.join("a"));
    r.menu(main_win::RECORD_MONITOR_ITEM);
    assert_eq!(r.action(main_win::RECORD_MONITOR, "Checked"), Some(true));
    let begin = asked(&r);
    assert_eq!(begin.iter().map(|a| a.1).collect::<Vec<_>>(), [None]);
    // no second question before the answer
    r.event(main, AppEvent::Wake);
    assert!(asked(&r).is_empty());
    let frame = |port, radio, sent, text: &str| {
        let call = |c: &str| ax25::Callsign::parse(c).unwrap();
        let f = ax25::Frame {
            dest: call("CQ"),
            src: call("DG1FAZ-1"),
            control: ax25::Control::U(ax25::Unnumbered::Ui),
            cmd: true,
            v2: true,
            pid: ax25::PID_TEXT,
            info: text.into(),
            ..Default::default()
        };
        let data = f.encode();
        RecordedFrame { port: PortId(port), radio, sent, at: 1_798_000_000_123, data }
    };
    let request = begin[0].0;
    r.core(CoreEvent::Frames { request, last: 7, frames: vec![] });
    std::thread::sleep(std::time::Duration::from_millis(800));
    r.event(main, AppEvent::Wake);
    let next = asked(&r);
    assert_eq!(next.iter().map(|a| a.1).collect::<Vec<_>>(), [Some(7)]);
    let frames =
        vec![frame(0, 0, true, "Hallo"), frame(5, 1, false, "x"), frame(0, 0, false, "Bake")];
    // an answer to somebody else, and one that comes twice
    r.core(CoreEvent::Frames { request, last: 9, frames: vec![frame(0, 0, false, "?")] });
    r.core(CoreEvent::Frames { request: next[0].0, last: 10, frames: frames.clone() });
    r.core(CoreEvent::Frames { request: next[0].0, last: 10, frames });
    r.menu(main_win::RECORD_MONITOR_ITEM);
    assert_eq!(r.action(main_win::RECORD_MONITOR, "Checked"), Some(false));
    let file = portable::fs::read(dir.join("a.pcapng")).unwrap();
    if let Some(out) = std::env::var_os("PAXON_TEST_PNG") {
        portable::fs::write(Path::new(&out).join("monitor.pcapng"), &file).unwrap();
    }
    let blocks = crate::pcapng::blocks(&file).unwrap();
    let kinds: Vec<u32> = blocks.iter().map(|b| b.0).collect();
    assert_eq!(kinds, [0x0A0D_0D0A, 1, 6, 1, 6, 6]);
    let has = |i: usize, s: &str| blocks[i].1.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(has(1, "AXUDP DB0ABC") && has(3, "Port 5") && has(2, "Hallo") && has(5, "Bake"));

    // a file that cannot be written, and a core that has no frames to give
    r.calls.borrow_mut().save = Some(dir.join("none").join("a.pcapng"));
    r.menu(main_win::RECORD_MONITOR_ITEM);
    assert!(r.app.ui.recording.is_none());
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.event(main, AppEvent::Wake);
    let boxes = r.calls.borrow().save_names.len();
    r.menu(main_win::RECORD_MONITOR_ITEM);
    assert_eq!(r.calls.borrow().save_names.len(), boxes);
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&r), vec![]);
    let _ = portable::fs::remove_dir_all(dir);
}

/// View › Follow connection: the connection heard last as text, from the frames the core has;
/// another one from the list, or by the monitor's menu.
#[test]
fn a_connection_is_read_along() {
    use crate::forms::follow::id as follow;
    use ax25::{Control as C, Supervisory, Unnumbered};
    use paxcore::{RecordedFrame, RequestId};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let asked = |r: &Rig| {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::Frames { request, after } => Some((request, after)),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let frame = |from: &str, to: &str, control, text: &str| {
        let call = |c: &str| ax25::Callsign::parse(c).unwrap();
        let f = ax25::Frame {
            dest: call(to),
            src: call(from),
            control,
            cmd: true,
            v2: true,
            pid: ax25::PID_TEXT,
            info: text.into(),
            ..Default::default()
        };
        let data = f.encode();
        RecordedFrame { port: PortId(0), radio: 0, sent: false, at: 1_798_000_000_123, data }
    };
    let i = |ns| C::I { ns, nr: 0 };
    let console = |r: &mut Rig, w| -> Vec<String> {
        let buf = r.root(w).find(follow::CONSOLE).unwrap().console().unwrap();
        // (without the time of day, which some regions write with AM or PM)
        let line = |y| {
            let l = buf.line(y).trim_end().to_string();
            match l.split_once(' ') {
                Some((t, rest)) if t.starts_with('[') && t.contains(':') => {
                    let half = ["AM ", "PM "].iter().find_map(|h| rest.strip_prefix(h));
                    format!("[{}", half.unwrap_or(rest))
                }
                _ => l,
            }
        };
        (0..=buf.cursor_y() as usize).map(line).filter(|l| !l.is_empty()).collect()
    };
    let list = |r: &mut Rig, w| {
        let root = r.root(w);
        let items = crate::controls::items(root, follow::CONNECTION);
        (items, crate::controls::selected(root, follow::CONNECTION))
    };

    r.menu(main_win::FOLLOW_CONNECTION_ITEM);
    let w = r.form(follow::FORM);
    assert!(!r.h.is_modal(w));
    assert_eq!(r.action(main_win::FOLLOW_CONNECTION, "Checked"), Some(true));
    assert_eq!(console(&mut r, w), ["[Noch nichts gehört]"]);
    let begin = asked(&r);
    assert_eq!(begin.iter().map(|a| a.1).collect::<Vec<_>>(), [Some(0)]);
    let frames = vec![
        frame("DB0XYZ", "DG2XX", i(4), "Mail\r"),
        frame("DG1FAZ", "CQ", C::U(Unnumbered::Ui), "Bake"),
        frame("DG1FAZ", "DB0ABC", C::U(Unnumbered::Sabm), ""),
        frame("DB0ABC", "DG1FAZ", C::U(Unnumbered::Ua), ""),
        frame("DB0ABC", "DG1FAZ", i(0), "Hallo\r"),
        frame("DB0ABC", "DG1FAZ", i(0), "Hallo\r"),
    ];
    // (an answer to somebody else)
    r.core(CoreEvent::Frames { request: RequestId(9999), last: 3, frames: frames.clone() });
    assert_eq!(list(&mut r, w), (vec![], None));
    r.core(CoreEvent::Frames { request: begin[0].0, last: 6, frames });
    let names = ["DG1FAZ \u{2013} DB0ABC", "DB0XYZ \u{2013} DG2XX"].map(String::from).to_vec();
    assert_eq!(list(&mut r, w), (names.clone(), Some(0)));
    let abc = ["[DG1FAZ ruft DB0ABC]", "[DB0ABC nimmt die Verbindung an]", "[DB0ABC]", "Hallo"];
    assert_eq!(console(&mut r, w), abc);

    // the other one, chosen from the list; what comes for it goes on there
    crate::controls::set_selected(r.root(w), follow::CONNECTION, Some(1));
    r.event(w, AppEvent::Control(Event::Change(follow::CONNECTION.into())));
    assert_eq!(console(&mut r, w), ["[DB0XYZ]", "Mail"]);
    std::thread::sleep(std::time::Duration::from_millis(800));
    r.event(main, AppEvent::Wake);
    let next = asked(&r);
    assert_eq!(next.iter().map(|a| a.1).collect::<Vec<_>>(), [Some(6)]);
    let frames = vec![
        frame("DB0XYZ", "DG2XX", i(6), "8"),
        frame("DG2XX", "DB0XYZ", C::S { kind: Supervisory::Rr, nr: 7 }, ""),
        frame("DB0ABC", "DG1FAZ", i(1), "Tag\r"),
    ];
    r.core(CoreEvent::Frames { request: next[0].0, last: 9, frames });
    let xyz = ["[DB0XYZ]", "Mail", "[DB0XYZ: hier fehlen Frames]", "[DB0XYZ]", "8"];
    assert_eq!(console(&mut r, w), xyz);
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        for (dark, name) in [(false, "follow.png"), (true, "follow-dark.png")] {
            r.root(w).render_as(&fonts, dark).save_png(Path::new(&dir).join(name)).unwrap();
        }
    }
    assert_eq!(list(&mut r, w), (names, Some(1)));

    // the monitor's menu: the connection of the frame at the caret
    r.event(main, AppEvent::KeyDown(Key::F(12), Mods::default()));
    for (kind, text) in [
        (paxcore::OutputKind::MonitorRx, "[000: DB0ABC > DG1FAZ I00^]\n"),
        (paxcore::OutputKind::MonitorText, "Hallo\n\n"),
    ] {
        let text = text.to_string();
        r.core(CoreEvent::Output { channel: paxcore::Console::Monitor, kind, text });
    }
    let monitor = crate::app::MONITOR_VIEW;
    let v = r.root(main).find(monitor).unwrap().console_view(&fonts);
    let buf = r.root(main).find_mut(monitor).unwrap().console_mut().unwrap();
    let y = buf.cursor_y();
    buf.move_caret(&v, 0, y - 2);
    r.event(main, AppEvent::Control(Event::ContextPopup(monitor.into())));
    r.menu(main_win::FOLLOW_THIS);
    assert_eq!(console(&mut r, w)[..4], abc);
    assert_eq!(list(&mut r, w).1, Some(0));

    r.menu(main_win::FOLLOW_CONNECTION_ITEM);
    assert!(r.h.find(follow::FORM).is_none() && r.app.ui.follow.is_none());
    assert_eq!(r.action(main_win::FOLLOW_CONNECTION, "Checked"), Some(false));
    // an older core has no frames
    r.core.old.store(true, std::sync::atomic::Ordering::SeqCst);
    r.menu(main_win::FOLLOW_CONNECTION_ITEM);
    assert!(r.h.find(follow::FORM).is_none());
}

#[test]
fn save_logs_the_channel() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("save");
    let file = dir.join("kanal.txt");
    r.calls.borrow_mut().save = Some(file.clone());
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(r.calls.borrow().save_names, vec!["Kanal01.txt".to_string()]);
    assert_eq!(r.action(main_win::SAVE, "Checked"), Some(true));
    assert_eq!(r.panel(1), "kanal.txt");
    r.core(CoreEvent::Output {
        channel: ch(1),
        kind: paxcore::OutputKind::Received,
        text: "Grüße\n".into(),
    });
    r.core(CoreEvent::Output {
        channel: ch(2),
        kind: paxcore::OutputKind::Received,
        text: "anderer Kanal\n".into(),
    });
    // prompts of the program are not saved
    r.core(CoreEvent::Output {
        channel: ch(1),
        kind: paxcore::OutputKind::Info,
        text: "<Paxon>: Hinweis\n".into(),
    });
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(r.action(main_win::SAVE, "Checked"), Some(false));
    assert_eq!(portable::fs::read(&file).unwrap(), b"Gr\xfc\xdfe\r\n");

    // the file exists: overwrite or append
    r.menu(main_win::SAVE_ITEM);
    let ask = r.form(overwrite::FORM);
    assert!(r.root(ask).find(overwrite::MESSAGE).unwrap().caption().contains("\"kanal.txt\""));
    r.close(ask, DialogResult::No);
    r.core(CoreEvent::Output {
        channel: ch(1),
        kind: paxcore::OutputKind::Received,
        text: "mehr\n".into(),
    });
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(portable::fs::read(&file).unwrap(), b"Gr\xfc\xdfe\r\nmehr\r\n");
    r.menu(main_win::SAVE_ITEM);
    let ask = r.form(overwrite::FORM);
    r.close(ask, DialogResult::Yes);
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(portable::fs::read(&file).unwrap(), b"");
    let _ = portable::fs::remove_dir_all(dir);
}

#[test]
fn progress_in_the_status_bar() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "TEST2");
    assert_eq!(r.action(main_win::LOCAL_ECHO, "Enabled"), Some(true));
    assert_eq!(r.action(main_win::CHANGEOVER, "Enabled"), Some(false));
    r.core(CoreEvent::CanCancel { channel: ch(1), can: true });
    assert_eq!(r.panel(1), "");
    // while the checksum is computed
    r.core(CoreEvent::Transfer {
        channel: ch(1),
        progress: Some(TransferProgress {
            file_name: "bild.jpg".into(),
            preparing: true,
            ..TransferProgress::default()
        }),
    });
    assert_eq!(r.panel(1), "Warte...");
    r.core(CoreEvent::Transfer {
        channel: ch(1),
        progress: Some(TransferProgress {
            file_name: "bild.jpg".into(),
            percent: 42.25,
            bytes: 3802,
            total: 9000,
            baud: 1200,
            preparing: false,
        }),
    });
    assert_eq!(r.panel(1), "bild.jpg (9k)");
    let main = r.main;
    assert!(r.root(main).find(main_win::PROGRESS).unwrap().visible);
    assert_eq!(r.root(main).find(main_win::PROGRESS_TEXT).unwrap().caption(), "42.3%");
    r.core(CoreEvent::CanCancel { channel: ch(1), can: false });
    assert!(!r.root(main).find(main_win::PROGRESS).unwrap().visible);
}

/// A settings file that could not be read is told in a message box once the main window runs.
#[test]
fn a_message_of_the_start_is_shown_in_a_message_box() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.app.report_at_start("Die Einstellungsdatei kann nicht gelesen werden.".into());
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    assert!(r.h.is_modal(msg));
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Die Einstellungsdatei kann nicht gelesen werden."
    );
    r.close(msg, DialogResult::Ok);
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "once");
}

#[test]
fn edit_actions_follow_the_focus() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let enter = |r: &mut Rig, name: String| {
        r.event(main, AppEvent::Control(Event::Enter(name.into())));
    };
    let state = |r: &mut Rig| {
        [main_win::CUT, main_win::COPY, main_win::PASTE, main_win::DELETE]
            .map(|a| r.action(a, "Enabled").unwrap_or(true))
    };
    // the console of the channel: only Copy
    enter(&mut r, console_name(1));
    assert_eq!(state(&mut r), [false, true, false, false]);
    // other controls leave them as they are
    enter(&mut r, main_win::STATUS_BAR.into());
    assert_eq!(state(&mut r), [false, true, false, false]);
    // the input line: all
    enter(&mut r, crate::app::input_name(1));
    assert_eq!(state(&mut r), [true, true, true, true]);
    enter(&mut r, console_name(1));
    // switching the channel puts the focus on its input line
    r.click(main, &button_name(2));
    assert_eq!(state(&mut r), [true, true, true, true]);
    // so does a click on the active channel's button, and coming back to Paxon
    enter(&mut r, console_name(2));
    r.click(main, &button_name(2));
    assert_eq!(state(&mut r), [true, true, true, true]);
    enter(&mut r, console_name(2));
    r.event(main, AppEvent::Activated);
    assert_eq!(state(&mut r), [true, true, true, true]);
    // the monitor's console
    r.click(main, &button_name(0));
    enter(&mut r, crate::app::MONITOR_VIEW.into());
    assert_eq!(state(&mut r), [false, true, false, false]);
}

#[test]
fn keys_of_the_channel() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    // without a hint on the button Ctrl+H shows nothing, but takes the key
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('h'), ctrl)), Flow::UsedUp);
    for i in 0..60 {
        r.write_console(&format!("Zeile {i}\r\n"));
    }
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Home, ctrl)), Flow::UsedUp);
    assert!(!r.root(main).find(&console_name(1)).unwrap().console().unwrap().at_bottom());
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::End, ctrl)), Flow::UsedUp);
    assert!(r.root(main).find(&console_name(1)).unwrap().console().unwrap().at_bottom());
    // Ctrl+1 without a connection sends nothing
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('1'), ctrl)), Flow::UsedUp);
    // Ctrl+Shift+digit puts the text block into the input line, also without a connection
    r.app.config.texts.text_2 = "Hallo %N".into();
    r.app.config.texts.text_0 = "73".into();
    let shift = Mods { ctrl: true, shift: true, ..Mods::default() };
    let input = |r: &mut Rig| {
        r.root(main)
            .find(&crate::app::input_name(1))
            .unwrap()
            .input_line()
            .unwrap()
            .text()
            .to_string()
    };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('2'), shift)), Flow::UsedUp);
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('0'), shift)), Flow::UsedUp);
    assert_eq!(input(&mut r), "Hallo ?73");
    // without a text nothing changes
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('5'), shift)), Flow::UsedUp);
    assert_eq!(input(&mut r), "Hallo ?73");
}

#[test]
fn box_lists_in_the_console() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let lines = [
        "DB0FFM>",
        "Board ALL:",
        "12 DL1ABC 14.03.24 12:00 1234 Erste",
        "13 DL2XYZ 14.03.24 12:30 999 Zweite",
        "DB0FFM> ",
    ];
    for l in lines {
        r.write_console(&format!("{l}\r\n"));
        // the core reports the lines of a list after their output
        if paxcore::boxlist::box_list_line(l).is_some() {
            r.core(CoreEvent::BoxListLine { channel: ch(1) });
        }
    }
    let buf =
        |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console().cloned().unwrap();
    let b = buf(&mut r);
    let row = |t: &str| (0..b.rows).find(|&y| b.line(y).starts_with(t)).unwrap() as i32;
    let (a, z) = (row("12 "), row("13 "));
    let image = |r: &mut Rig, y: i32| buf(r).header(y).unwrap().image;
    assert_eq!((image(&mut r, a), image(&mut r, z), image(&mut r, row("Board"))), (4, 4, 0));

    // F11 in the input line: the console with the caret on the last list line
    let focused = |r: &mut Rig, n: &str| r.root(main).find(n).unwrap().ui.focused;
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::F(11), Mods::default())), Flow::UsedUp);
    assert!(focused(&mut r, &console_name(1)));
    let v = r.root(main).find(&console_name(1)).unwrap().console_view(&fonts);
    assert_eq!(buf(&mut r).caret(&v), (0, z));
    // Ctrl+Up: no list before this one
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Up, ctrl)), Flow::UsedUp);
    assert_eq!(buf(&mut r).caret(&v), (0, z));

    // E marks for erasing and goes down; Up, then R (Space) for reading
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('e'), Mods::default())), Flow::UsedUp);
    assert_eq!(image(&mut r, z), 1);
    assert_eq!(buf(&mut r).caret(&v).1, z + 1);
    // (the harness gives the keys to the program only, not to the console)
    let caret_to = |r: &mut Rig, y: i32| {
        r.root(main)
            .find_mut(&console_name(1))
            .unwrap()
            .console_mut()
            .unwrap()
            .move_caret(&v, 0, y);
    };
    caret_to(&mut r, a);
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Space, Mods::default())), Flow::UsedUp);
    assert_eq!(image(&mut r, a), 3);
    // other letters beep and go no further
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('x'), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 1);
    // off the lists the letters go on, to the input line (`Console::typing_to_input`)
    caret_to(&mut r, row("Board"));
    for k in [Key::Char('x'), Key::Char('e'), Key::Space] {
        assert_eq!(r.event(main, AppEvent::KeyDown(k, Mods::default())), Flow::Continue);
    }
    assert_eq!(r.calls.borrow().beeps, 1);
    assert_eq!(image(&mut r, row("Board")), 0);

    // the console's menu offers the box commands on a list line only
    let popup = |r: &mut Rig| {
        let (app, _) = (&mut r.app, &r.forms);
        let mut offered = false;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            offered = app.box_popup(cx, &console_name(1));
            Flow::Continue
        });
        offered
    };
    caret_to(&mut r, z + 1);
    assert!(!popup(&mut r), "the caret is on the prompt line");
    caret_to(&mut r, z);
    assert!(popup(&mut r));
    // Uncheck of the menu: the line keeps its dot, the caret its line
    r.menu(main_win::BOX_UNCHECK);
    assert_eq!(image(&mut r, z), 4);
    r.menu(main_win::BOX_ERASE);
    assert_eq!(image(&mut r, z), 1);
    assert_eq!(buf(&mut r).caret(&v).1, z);

    // a click in the gutter toggles reading
    r.event(main, AppEvent::Control(Event::GutterClick(console_name(1).into(), a)));
    assert_eq!(image(&mut r, a), 4);
    r.event(main, AppEvent::Control(Event::GutterClick(console_name(1).into(), a)));
    assert_eq!(image(&mut r, a), 3);

    // Enter sends (no connection here) and the marks are dots again; the input line has the
    // focus
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Enter, Mods::default())), Flow::UsedUp);
    assert_eq!((image(&mut r, a), image(&mut r, z)), (4, 4));
    assert!(focused(&mut r, &input_name(1)));
    assert!(r.app.model.channels[1].ui.box_list.is_none());
}

#[test]
fn dropped_text_and_dragging_over_the_channel_buttons() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let over = |r: &mut Rig, target: &str| {
        r.event(main, AppEvent::DragOver { target: Some(target.into()) })
    };
    let text = |r: &mut Rig, text: &str, target: &str| {
        r.event(main, AppEvent::DroppedText { text: text.into(), target: Some(target.into()) });
    };
    // a drop is taken only by a connected channel
    assert_eq!(over(&mut r, &button_name(3)), Flow::Continue);
    r.connect(3, "DB0XYZ");
    assert_eq!(over(&mut r, &button_name(3)), Flow::TakeDrop);
    assert_eq!(over(&mut r, &button_name(0)), Flow::Continue);
    assert_eq!(over(&mut r, main_win::STATUS_BAR), Flow::Continue);
    // resting on a channel button switches to its channel after a moment
    r.app.model.active = 1;
    over(&mut r, &button_name(2));
    assert_eq!(r.app.model.active, 1);
    // (the mouse has rested there long enough)
    if let Some((_, since, _)) = &mut r.app.drag_hover {
        *since -= std::time::Duration::from_millis(200);
    }
    over(&mut r, &button_name(2));
    assert_eq!(r.app.model.active, 2);
    // on a console: the current channel, which is not connected
    assert_eq!(over(&mut r, &console_name(1)), Flow::Continue);
    r.event(main, AppEvent::DragLeave);
    assert!(r.app.drag_hover.is_none());

    // text dropped on a connected channel: its wizard sends text, on the text page
    text(&mut r, "Hallo\r\nWelt", &button_name(3));
    assert_eq!(r.app.model.active, 3);
    let w = r.form(send::FORM);
    assert!(ui::checked(r.root(w), send::SEND_TEXT));
    assert!(!ui::enabled(r.root(w), send::SEND_FILES));
    assert!(ui::checked(r.root(w), send::PROTOCOL_TEXT));
    assert_eq!(ui::text(r.root(w), send::TEXT), "Hallo\nWelt");
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::TEXT_PAGE);
    assert!(ui::enabled(r.root(w), send::DONE));
    // more text is appended on a line of its own
    text(&mut r, "73", &console_name(3));
    assert_eq!(r.h.names().iter().filter(|n| *n == send::FORM).count(), 1);
    assert_eq!(ui::text(r.root(w), send::TEXT), "Hallo\nWelt\n73");
    assert!(r.h.take_fronted().contains(&w));
}

/// The consoles get their text from the journals of the core, asked for at the start; the
/// text written ahead in the input lines is kept by the program itself.
#[test]
fn console_text_comes_from_the_core_and_input_text_is_kept_across_restarts() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    let main = r.main;
    for no in [0, 2] {
        let buf = r.root(main).find_mut(&console_name(no)).unwrap().console_mut().unwrap();
        buf.write("alt\r\n");
    }
    // two at a time, that of the active channel first; the core has text for two
    let mut asked = Vec::new();
    let mut waiting = std::collections::VecDeque::new();
    loop {
        for c in r.core.take_sent() {
            if let Command::JournalPage { request, channel, before, count } = c {
                assert_eq!((before, count), (None, 100));
                asked.push(channel.index());
                waiting.push_back((request, channel));
            }
        }
        assert!(waiting.len() <= 2, "{waiting:?}");
        let Some((request, channel)) = waiting.pop_front() else { break };
        let no = channel.index();
        let run = paxcore::JournalRun {
            kind: paxcore::OutputKind::Received,
            time: 1_766_000_000,
            text: format!("Kanal {no}"),
        };
        let line = paxcore::JournalLine { runs: vec![run], end: Some(0), ..Default::default() };
        let lines = if [0, 2].contains(&no) { vec![line] } else { Vec::new() };
        r.core(CoreEvent::JournalPage { request, channel, lines });
    }
    assert_eq!(asked, [1, 0, 2, 3, 4]);
    let text = |r: &mut Rig, no: usize| {
        let buf = r.root(main).find(&console_name(no)).unwrap().console().cloned().unwrap();
        (0..buf.rows).map(|y| buf.line(y)).collect::<Vec<_>>().join("\n")
    };
    for no in [0, 2] {
        // in place of what the console had
        assert!(text(&mut r, no).ends_with(&format!("Kanal {no}\n")), "{}", text(&mut r, no));
        assert!(!text(&mut r, no).contains("alt"));
    }
    // the text written ahead in the input lines; the first and the last paragraph sent
    let marks = |text: &str, sent: &[&str]| -> Vec<bool> {
        let paragraphs = text.split('\n').map(|p| (p, sent.contains(&p)));
        let mut v: Vec<bool> =
            paragraphs.flat_map(|(p, s)| std::iter::repeat_n(s, p.chars().count() + 1)).collect();
        v.pop();
        v
    };
    let all = "gesendet\nvorgeschrieben\nauch gesendet";
    let ahead = "vorgeschrieben";
    let sent = marks(all, &["gesendet", "auch gesendet"]);
    let set_input = |r: &mut Rig, no: usize, text: &str, sent: &[bool]| {
        let il = r.root(main).find_mut(&input_name(no)).unwrap().input_line_mut().unwrap();
        il.restore(text, sent);
    };
    set_input(&mut r, 2, all, &sent);
    set_input(&mut r, 1, "weg", &[]);
    // the monitor's, sent
    set_input(&mut r, 0, "Bake\n", &marks("Bake\n", &["Bake"]));
    // after each event, into the mapped files: there without the end of the program (a crash)
    let save = |r: &mut Rig| {
        let app = &mut r.app;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            app.save_input_lines(cx);
            Flow::Continue
        });
    };
    save(&mut r);
    let buffers = dir.path().join("Text Buffers");
    // the program writes no console text of its own
    assert!(!buffers.join("Buffer02.pxm").exists());
    let input_file = |no: usize| buffers.join(format!("Input{no:02X}.txt"));
    assert!(input_file(1).is_file() && input_file(2).is_file() && input_file(0).is_file());
    // an input line all sent: its file goes
    set_input(&mut r, 1, "weg\n", &[true, true, true, false]);
    save(&mut r);
    assert!(!input_file(1).exists());
    // OK in the settings sets the colours anew: what was sent stays sent
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    r.press(s, settings::OK);
    save(&mut r);
    assert!(!input_file(1).exists(), "sent text is no text written ahead");
    let kept = portable::fs::read_to_string(input_file(2)).unwrap();
    assert!(kept.ends_with("\nvorgeschrieben"), "{kept:?}");
    let form = r.root(main).clone();
    r.app.save_input_lines_of(&form);
    std::mem::drop(r);

    // the next start: the text written ahead is back; the files of a channel no longer
    // there go
    portable::fs::write(input_file(9), b"alt").unwrap();
    let forms = Forms::default();
    let mut config = config::Config::default();
    config.general.channels = 4;
    let mut form = forms.load(main_win::FORM, &fonts).unwrap();
    build_main_window(&mut form, &fonts, &config);
    crate::app::textbuffers::load_input_lines(&mut form, Some(&buffers), 4);
    assert!(!input_file(9).exists());
    // the input lines with the text written ahead only, without what was sent before and
    // after it, the caret in the empty line after it
    let input = |no: usize| form.find(&input_name(no)).unwrap().input_line().unwrap();
    let shown = format!("{ahead}\n");
    assert_eq!(input(2).text(), shown);
    assert_eq!(input(2).sent(), marks(&shown, &[]));
    let end = shown.chars().count();
    assert_eq!(input(2).state.selection(), (end, end));
    assert_eq!(input(1).text(), "");
    // the monitor's keeps what was sent, marked as sent
    assert_eq!(input(0).text(), "Bake\n");
    assert_eq!(input(0).sent()[..4], [true; 4]);
}

/// The journals still to come: that of the channel looked at is next, and those of the channels
/// the core has more are fetched too.
#[test]
fn the_journals_come_in_the_order_they_are_wanted() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let pages = |r: &mut Rig| -> Vec<(paxcore::RequestId, usize)> {
        let page = |c| match c {
            Command::JournalPage { request, channel, .. } => Some((request, channel.index())),
            _ => None,
        };
        r.core.take_sent().into_iter().filter_map(page).collect()
    };
    let answer = |r: &mut Rig, (request, no): (paxcore::RequestId, usize)| {
        let channel = Console::new(no).unwrap();
        r.core(CoreEvent::JournalPage { request, channel, lines: Vec::new() });
    };
    let first = pages(&mut r);
    assert_eq!(first.iter().map(|p| p.1).collect::<Vec<_>>(), [1, 0]);
    let main = r.main;
    r.h.event(main, AppEvent::Wake, &mut |cx, _| {
        r.app.activate(cx, 4);
        Flow::Continue
    });
    // a core with more channels
    let channels = ChannelNo::up_to(6)
        .map(|channel| paxcore::ChannelSnapshot {
            info: ChannelInfo { channel, ..Default::default() },
            ..Default::default()
        })
        .collect();
    let snapshot = Box::new(paxcore::Snapshot { channels, ..Default::default() });
    r.core(CoreEvent::Snapshot { request: paxcore::RequestId::default(), snapshot });
    assert_eq!(pages(&mut r), [], "two are under way");
    answer(&mut r, first[0]);
    let next = pages(&mut r);
    assert_eq!(next[0].1, 4, "the channel looked at");
    let mut order = Vec::new();
    let mut waiting = vec![first[1], next[0]];
    while let Some(p) = waiting.pop() {
        answer(&mut r, p);
        let more = pages(&mut r);
        order.extend(more.iter().map(|p| p.1));
        waiting.extend(more);
    }
    assert_eq!(order, [2, 3, 5, 6]);

    // no connection: asked for once it is back, resumed without the state asked anew
    let connected = |r: &mut Rig, on: bool| {
        r.core.refuse.store(!on, std::sync::atomic::Ordering::SeqCst);
        r.core.link.lock().unwrap().as_mut().unwrap().connected = on;
        r.event(main, AppEvent::Wake);
    };
    connected(&mut r, false);
    r.app.request_journals();
    assert_eq!(pages(&mut r), []);
    connected(&mut r, true);
    assert_eq!(pages(&mut r).iter().map(|p| p.1).collect::<Vec<_>>(), [4, 0]);
}

/// Of long journals the last lines of every channel come first, then the older ones, one page at a
/// time and above what has come meanwhile; those of a console that is cleared do not come any more.
#[test]
fn the_older_lines_of_the_journals_come_last() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let mut journals = Vec::new();
    for no in 0..=4 {
        let mut j = paxcore::journal::Journal::new(1250);
        for i in 0..[0, 700, 300, 100, 5][no] {
            j.write(paxcore::OutputKind::Received, &format!("K{no} {i}\n"), 1_766_000_000);
        }
        journals.push(j);
    }
    let mut asked: Vec<(usize, bool)> = Vec::new();
    let mut waiting = std::collections::VecDeque::new();
    let mut step = |r: &mut Rig, asked: &mut Vec<(usize, bool)>| {
        for c in r.core.take_sent() {
            if let Command::JournalPage { request, channel, before, count } = c {
                asked.push((channel.index(), before.is_some()));
                waiting.push_back((request, channel, before, count));
            }
        }
        let older = waiting.iter().filter(|w| w.2.is_some()).count();
        assert!(waiting.len() <= 2 && older <= 1, "{waiting:?}");
        let Some((request, channel, before, count)) = waiting.pop_front() else { return false };
        let lines = journals[channel.index()].page(before, count);
        r.core(CoreEvent::JournalPage { request, channel, lines });
        true
    };
    let line = |r: &mut Rig, no: usize, from_end: usize| {
        let buf = r.root(main).find(&console_name(no)).unwrap().console().unwrap();
        buf.line(buf.rows - 1 - from_end)
    };
    while asked.len() < 6 {
        assert!(step(&mut r, &mut asked));
    }
    let first = |no| (no, false);
    assert_eq!(asked, [first(1), first(0), first(2), first(3), first(4), (1, true)]);
    // (one page of the older ones is there, more are to come)
    assert_eq!([line(&mut r, 1, 300), line(&mut r, 1, 301)], ["K1 400", ""]);
    let kind = paxcore::OutputKind::Received;
    r.core(CoreEvent::Output { channel: ch(1), kind, text: "neu\n".into() });
    // the console of channel 3 is cleared before its older lines are asked for
    r.app.journal_cleared(3);
    while step(&mut r, &mut asked) {}
    assert!(!asked.contains(&(3, true)), "{asked:?}");
    let older: Vec<usize> = asked.iter().filter(|a| a.1).map(|a| a.0).collect();
    assert!(older.is_sorted() && older.contains(&2), "{asked:?}");
    for (no, n, new) in [(1, 700, 1), (2, 300, 0)] {
        for i in 0..n {
            assert_eq!(line(&mut r, no, n + new - i), format!("K{no} {i}"));
        }
        assert_eq!(line(&mut r, no, n + new + 1), "");
    }
    assert_eq!(line(&mut r, 1, 1), "neu");
}

/// At the start the program asks for the core's state and takes it as the events would
/// have made it.
#[test]
fn the_state_of_the_core_is_taken_at_the_start() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let sent = r.core.take_sent();
    assert!(sent.iter().any(|c| matches!(c, Command::Snapshot { .. })));
    assert!(sent.contains(&Command::Subscribe { channels: None, monitor: true }));
    let mut channels: Vec<paxcore::ChannelSnapshot> = ChannelNo::up_to(5)
        .map(|channel| paxcore::ChannelSnapshot {
            info: ChannelInfo { channel, ..Default::default() },
            ..Default::default()
        })
        .collect();
    channels[1].info.status = ConnStatus::Connected;
    channels[1].info.call = "DB0XYZ".into();
    channels[1].link = Some(paxcore::LinkStatus { tries: 3, ..Default::default() });
    channels[1].send_queue = vec!["a.txt".into()];
    let snapshot = paxcore::Snapshot { channels, ..Default::default() };
    r.core(CoreEvent::Snapshot {
        request: paxcore::RequestId::default(),
        snapshot: Box::new(snapshot),
    });
    let m = &r.app.model;
    assert_eq!(m.info(2).unwrap().call, "DB0XYZ");
    assert_eq!(m.channels[2].link.unwrap().tries, 3);
    assert_eq!(m.channels[2].ui.queue, ["a.txt"]);
    assert_eq!(m.channel_count(), 5);
}

#[test]
fn edit_context_menu_has_the_texts_of_the_program() {
    use widgets::edit::MenuCommand as M;
    let fonts = crate::resources::fonts();
    let _r = Rig::new(&fonts);
    // set at the start, from the catalog (the tests run in German)
    let texts = i18n::edit_menu::UNDO;
    assert_eq!(M::Undo.caption(), texts.text());
    assert_eq!(M::SelectAll.caption(), i18n::edit_menu::SELECT_ALL.text());
    assert_eq!(i18n::edit_menu::CUT.text_in(i18n::Language::English), "Cu&t");
    assert_eq!(i18n::edit_menu::PASTE.text_in(i18n::Language::French), "C&oller");
}

#[test]
fn f11_with_a_modifier_is_not_the_box_list_key() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let input = input_name(r.app.model.active);
    r.h.set_focus(main, &input);
    let shift = Mods { shift: true, ..Mods::default() };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::F(11), Mods::default())), Flow::UsedUp);
    assert_ne!(r.event(main, AppEvent::KeyDown(Key::F(11), shift)), Flow::UsedUp);
}

#[test]
fn channel_count_changes_without_restart() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let changed = |r: &mut Rig, n: usize| {
        let app = &mut r.app;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            app.channels_changed(cx, n);
            Flow::Continue
        });
    };
    let buttons = |r: &mut Rig| -> Vec<String> {
        let bar = r.root(main).bar(main_win::CHANNEL_BAR).unwrap();
        bar.items.iter().map(|b| b.name.clone()).collect()
    };
    let before = buttons(&mut r);
    assert_eq!(before.len(), 5);
    // more channels: consoles, input lines and buttons, the monitor's button stays last
    changed(&mut r, 6);
    assert_eq!(r.app.model.channel_count(), 6);
    // the settings keep what the user set: the core's word is no change of this window
    assert_eq!(r.app.config.general.channels, 4);
    assert!(r.root(main).find(&console_name(6)).is_some_and(|c| c.console().is_some()));
    assert!(r.root(main).find(&input_name(6)).is_some());
    let after = buttons(&mut r);
    assert_eq!(after.len(), 7);
    assert_eq!(after.last(), before.last());
    assert_eq!(r.app.model.channels.len(), 7);
    assert_eq!(r.app.model.channels[6].info.channel, 6);
    // F6 reaches the new channel
    r.event(main, AppEvent::KeyDown(Key::F(6), Mods::default()));
    assert_eq!(r.app.model.active, 6);
    // fewer: the active channel moves down, the controls go
    changed(&mut r, 2);
    assert_eq!(r.app.model.active, 2);
    assert!(r.root(main).find(&console_name(3)).is_none());
    assert!(r.root(main).find(&input_name(3)).is_none());
    assert_eq!(buttons(&mut r).len(), 3);
    assert_eq!(r.app.model.channels.len(), 3);
}

#[test]
fn console_rows_and_font_without_restart() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let rows = r.app.config.general.console_rows;
    let buffer_rows =
        |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console().unwrap().rows;
    assert_eq!(buffer_rows(&mut r), rows as usize);
    // other rows: asked first; "Nein" keeps them and OK goes on
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    ui::set_text(r.root(s), general::LINES, &(rows + 100).to_string());
    r.click(s, settings::OK);
    let msg = r.form(msg_box::FORM);
    assert!(r.h.find(settings::FORM).is_some());
    r.close(msg, DialogResult::No);
    assert!(r.h.find(settings::FORM).is_none());
    assert_eq!(r.app.config.general.console_rows, rows);
    assert_eq!(buffer_rows(&mut r), rows as usize);
    // "Ja": the consoles have the new rows at once; the font size too
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    ui::set_text(r.root(s), general::LINES, &(rows + 100).to_string());
    let combo = r.root(s).find_mut(display::FONT_SIZE).unwrap();
    let i = crate::settings_form::FONT_PERCENTS.iter().position(|&p| p == 150).unwrap();
    combo.set_selected(Some(i));
    r.click(s, settings::APPLY);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert_eq!(r.app.config.general.console_rows, rows + 100);
    assert_eq!(buffer_rows(&mut r), (rows + 100) as usize);
    assert_eq!(r.root(main).find(&console_name(2)).unwrap().font.height, -18);
    assert_eq!(r.root(main).find(&input_name(1)).unwrap().font.height, -18);
    // Apply leaves the dialog open
    assert!(r.h.find(settings::FORM).is_some());
}

/// Ctrl+Plus/Minus and Ctrl+wheel in the main window step through the font sizes of the display
/// page, for consoles and input lines at once, and stop at the smallest and largest.
#[test]
fn ctrl_plus_minus_and_ctrl_wheel_change_the_console_font() {
    use crate::settings_form::{FONT_PERCENTS, console_font};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    let height = |r: &mut Rig, name: &str| r.root(main).find(name).unwrap().font.height;
    let expect = |r: &Rig, p: u32| {
        assert_eq!(r.app.config.display.font_percent, p);
        console_font(p as i64, r.app.config.display.modern_font).1 as i32
    };
    assert_eq!(r.app.config.display.font_percent, 100);
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('+'), ctrl)), Flow::UsedUp);
    let h = expect(&r, 125);
    assert_eq!(height(&mut r, &console_name(1)), h);
    assert_eq!(height(&mut r, &input_name(2)), h);
    assert_eq!(height(&mut r, crate::app::MONITOR_VIEW), h);
    // "+" as Shift+"=" on a US keyboard
    let ctrl_shift = Mods { shift: true, ..ctrl };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('='), ctrl_shift)), Flow::UsedUp);
    expect(&r, 150);
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('-'), ctrl)), Flow::UsedUp);
    expect(&r, 125);
    // the wheel: a notch per size, no further than the ends
    assert_eq!(r.event(main, AppEvent::ZoomWheel(-5)), Flow::UsedUp);
    let h = expect(&r, FONT_PERCENTS[0]);
    assert_eq!(height(&mut r, &console_name(1)), h);
    r.event(main, AppEvent::ZoomWheel(2));
    expect(&r, FONT_PERCENTS[2]);
    r.event(main, AppEvent::ZoomWheel(99));
    expect(&r, *FONT_PERCENTS.last().unwrap());
    // Ctrl+0: back to 100 %
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('0'), ctrl)), Flow::UsedUp);
    let h = expect(&r, 100);
    assert_eq!(height(&mut r, &console_name(1)), h);
    r.event(main, AppEvent::ZoomWheel(99));
    // without Ctrl, or with AltGr (Ctrl+Alt), "-" is no zoom
    let alt_gr = Mods { alt: true, ..ctrl };
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('-'), alt_gr)), Flow::Continue);
    expect(&r, *FONT_PERCENTS.last().unwrap());
    // other forms let the wheel scroll
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    assert_eq!(r.event(s, AppEvent::ZoomWheel(1)), Flow::Continue);
}

#[test]
fn open_dialogs_come_to_the_front_again() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    r.h.take_fronted();
    r.click(main, main_win::SETTINGS);
    assert_eq!(r.h.take_fronted(), vec![s]);
    assert_eq!(r.h.names().iter().filter(|n| *n == settings::FORM).count(), 1);
    r.close(s, DialogResult::Cancel);
    r.menu(main_win::STATIONS_ITEM);
    let d = r.form(stations_win::FORM);
    r.h.take_fronted();
    r.menu(main_win::STATIONS_ITEM);
    assert_eq!(r.h.take_fronted(), vec![d]);
}

#[test]
fn channel_button_hint_names_the_station() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let info = ChannelInfo {
        channel: ch(1),
        status: ConnStatus::Connected,
        call: "DB0TST".into(),
        ..ChannelInfo::default()
    };
    let hint = |r: &mut Rig, name: Option<&str>| {
        let root = r.root(main);
        App::update_button(root, &info, name, false);
        root.find_item(&crate::app::button_name(1)).unwrap().hint.clone()
    };
    assert!(hint(&mut r, None).starts_with("DB0TST\rName: Unbekannt\rTyp: "));
    // an entry without a name: empty
    assert!(hint(&mut r, Some("")).starts_with("DB0TST\rName: \rTyp: "));
    assert!(hint(&mut r, Some("Testdigi")).contains("Name: Testdigi"));
}

/// The status bar shows the station type of the active channel's connection once it is known
/// (recognized or set in the station database), and nothing without a connection.
#[test]
fn the_status_bar_shows_the_station_type() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    let info = |status, station_type| CoreEvent::Channel {
        info: ChannelInfo {
            channel: ch(1),
            status,
            call: "DB0TST".into(),
            my_call: "TEST1".into(),
            station_type,
            ..ChannelInfo::default()
        },
    };
    r.core(info(ConnStatus::Connected, paxcore::StationType::Unknown));
    assert_eq!(r.panel(4), "");
    r.core(info(ConnStatus::Connected, paxcore::StationType::Box));
    // the own call and the other station's before it, the link fields after it
    assert_eq!([r.panel(2), r.panel(3), r.panel(4)], ["TEST1", "DB0TST", "Mailbox"]);
    r.core(info(ConnStatus::Disconnected, paxcore::StationType::Box));
    assert_eq!([r.panel(2), r.panel(3), r.panel(4)], ["", "", ""]);
}

#[test]
fn connect_and_disconnect_disable_the_edit_actions_until_the_focus_moves() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    let state = |r: &mut Rig| {
        [main_win::CUT, main_win::COPY, main_win::PASTE, main_win::DELETE]
            .map(|a| r.action(a, "Enabled").unwrap_or(true))
    };
    // the core's events as on_event passes them (AppEvent::Wake)
    let wake = |r: &mut Rig, e: CoreEvent| {
        let before = r.app.active_connection();
        r.core(e);
        let app = &mut r.app;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            app.connection_changed_edit_actions(cx, before);
            Flow::Continue
        });
    };
    let info = |channel: usize, status: ConnStatus| CoreEvent::Channel {
        info: ChannelInfo {
            channel: ChannelNo::new(channel).unwrap(),
            status,
            call: "DL1ABC".into(),
            my_call: "TEST1".into(),
            ..ChannelInfo::default()
        },
    };
    r.event(main, AppEvent::Control(Event::Enter(input_name(1).into())));
    assert_eq!(state(&mut r), [true; 4]);
    // a connection on another channel changes nothing
    wake(&mut r, info(2, ConnStatus::Connected));
    assert_eq!(state(&mut r), [true; 4]);
    // set up on the active channel: all off
    wake(&mut r, info(1, ConnStatus::Connecting));
    assert_eq!(state(&mut r), [false; 4]);
    // until the focus moves
    r.event(main, AppEvent::Control(Event::Enter(input_name(1).into())));
    assert_eq!(state(&mut r), [true; 4]);
    // connected after connecting: still the same connection
    wake(&mut r, info(1, ConnStatus::Connected));
    assert_eq!(state(&mut r), [true; 4]);
    // its end: all off again
    wake(&mut r, info(1, ConnStatus::Disconnected));
    assert_eq!(state(&mut r), [false; 4]);
    r.event(main, AppEvent::Control(Event::Enter(console_name(1).into())));
    assert_eq!(state(&mut r), [false, true, false, false]);
}

/// A dialog taken out of the register for a call is back in its place after the call, also
/// when the call panics (the event loop catches the panic and the program goes on, PX-7).
#[test]
fn a_dialog_taken_out_comes_back_after_a_panic() {
    struct Probe(String);
    impl crate::app::dialogs::Dialog for Probe {}
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let f = r.forms.load(crate::forms::info::id::FORM, &fonts).unwrap();
    let id = r.h.open(f);
    r.app.dialogs.add(id, Probe("a".into()));
    let app = &mut r.app;
    // the result of the call, the dialog as the call left it
    let n = app.with_dialog_of::<Probe, _>(|app, d| {
        assert!(app.dialogs.find_mut::<Probe>().is_none());
        d.0.push('b');
        7
    });
    assert_eq!(n, Some(7));
    assert_eq!(
        app.dialogs.find_mut::<Probe>().map(|(f, d)| (f, d.0.clone())),
        Some((id, "ab".into()))
    );
    // a panic goes on to the caller, with the dialog in place
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        app.with_dialog_at::<Probe, ()>(id, |_, d| {
            d.0.push('c');
            std::panic::resume_unwind(Box::new("stop"));
        })
    }));
    assert_eq!(result.unwrap_err().downcast_ref::<&str>(), Some(&"stop"));
    assert_eq!(app.dialogs.find_mut::<Probe>().map(|(_, d)| d.0.clone()), Some("abc".into()));
}

/// Edit › Find: the matches in the active channel's console get a background, Find next
/// selects them one after the other (upwards first), the dialog counts them; closing it takes
/// the background away, Ctrl+G still goes on.
#[test]
fn find_marks_counts_and_selects_in_the_console() {
    use crate::forms::find::id as find;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    r.write_console("Hallo DB0XYZ\r\nnichts\r\nDB0XYZ hier\r\n");
    r.menu(main_win::FIND_ITEM);
    let f = r.form(find::FORM);
    assert!(!r.h.is_modal(f));
    let main = r.main;
    let buf =
        |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console().cloned().unwrap();
    ui::set_text(r.root(f), find::TEXT, "db0xyz");
    r.event(f, AppEvent::Control(Event::Change(find::TEXT.into())));
    assert_eq!(caption(r.root(f), find::COUNT), "Treffer: 2");
    assert!(buf(&mut r).search().is_some());
    r.click(f, find::FIND_NEXT);
    let b = buf(&mut r);
    assert_eq!((b.selected_text(), b.selection().unwrap().left), ("DB0XYZ".into(), 0));
    r.menu(main_win::FIND_NEXT_ITEM);
    assert_eq!(buf(&mut r).selection().unwrap().left, 6, "the one above");
    // the case
    ui::set_checked(r.root(f), find::MATCH_CASE, true);
    r.click(f, find::MATCH_CASE);
    assert_eq!(caption(r.root(f), find::COUNT), "Nicht gefunden");
    r.click(f, find::FIND_NEXT);
    assert_eq!(r.calls.borrow().beeps, 1);
    ui::set_checked(r.root(f), find::MATCH_CASE, false);
    r.click(f, find::MATCH_CASE);
    r.close(f, DialogResult::Cancel);
    assert!(r.h.find(find::FORM).is_none());
    assert!(buf(&mut r).search().is_none(), "no background without the dialog");
    // Find next without the dialog
    r.menu(main_win::FIND_NEXT_ITEM);
    assert!(r.h.find(find::FORM).is_none());
    assert_eq!(buf(&mut r).selection().unwrap().left, 0);
    assert!(buf(&mut r).search().is_none(), "nor with Ctrl+G alone");
    // a selection in one line is what the dialog opens with
    r.menu(main_win::FIND_ITEM);
    let f = r.form(find::FORM);
    assert_eq!(ui::text(r.root(f), find::TEXT), "DB0XYZ");
}

/// View › Link inspector: the path and the counters of the channel's link, a sample a second
/// in the charts; it stays with its channel, and another channel gets a window of its own.
#[test]
fn each_channel_has_a_link_inspector() {
    use crate::forms::link_inspector::id as li;
    use paxcore::{L2Stats, LinkStats, LinkStatus};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    r.connect(1, "DB0XYZ");
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    let w = r.form(li::FORM);
    assert!(!r.h.is_modal(w));
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(true));
    let l2 = L2Stats {
        srtt: 800,
        t1: 3000,
        i_sent: 12,
        i_resent: 1,
        i_received: 9,
        ..Default::default()
    };
    let stats = LinkStats {
        status: Some(LinkStatus { unack: 2, max_frame: Some(7), ..Default::default() }),
        rx_bytes: 1000,
        tx_bytes: 200,
        l2: Some(l2),
    };
    r.core(CoreEvent::LinkStats {
        request: paxcore::RequestId::default(),
        channel: ch(1),
        stats: Some(stats),
    });
    r.core(CoreEvent::LinkStats {
        request: paxcore::RequestId::default(),
        channel: ch(1),
        stats: Some(LinkStats { rx_bytes: 3000, ..stats }),
    });
    assert_eq!(caption(r.root(w), li::PATH), "TEST1 > DB0XYZ");
    assert_eq!(r.root(w).caption(), "Paxon - Link-Inspektor - Kanal 1");
    assert_eq!(
        caption(r.root(w), li::FRAME_COUNTS),
        "I-Frames: 12 gesendet, davon 1 wiederholt; 9 empfangen; REJ: 0"
    );
    assert_eq!(caption(r.root(w), li::BYTE_COUNTS), "Bytes: 3000 empfangen, 200 gesendet");
    let series = |r: &mut Rig, name: &str| match &r.root(w).find(name).unwrap().kind {
        Kind::Chart(c) => c.series.iter().map(|s| s.values.clone()).collect::<Vec<_>>(),
        _ => panic!("{name} is no chart"),
    };
    let throughput = series(&mut r, li::THROUGHPUT);
    assert_eq!(throughput[0].len(), 2);
    assert!(throughput[0][1] > 0.0, "bytes received a second");
    assert_eq!(series(&mut r, li::FRAMES), [vec![7.0, 7.0], vec![2.0, 2.0]]);
    assert_eq!(series(&mut r, li::TIMES), [vec![3.0, 3.0], vec![0.8, 0.8]]);
    // answers for another channel do not count
    r.core(CoreEvent::LinkStats {
        request: paxcore::RequestId::default(),
        channel: ch(2),
        stats: Some(stats),
    });
    assert_eq!(series(&mut r, li::FRAMES)[0].len(), 2);
    // another channel becomes the active one: the window stays with its own, the menu is
    // about the one of the new channel
    r.root(w).window_mut().unwrap().placement =
        widgets::widget::Placement::Saved { x: 100, y: 50, scale: None };
    let main = r.main;
    r.click(main, &button_name(2));
    r.event(main, AppEvent::Wake);
    assert_eq!(caption(r.root(w), li::PATH), "TEST1 > DB0XYZ");
    assert_eq!(series(&mut r, li::FRAMES)[0].len(), 2);
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(false));
    // its own window, a little beside the first, without a link there
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(true));
    let forms: Vec<_> = r.app.ui.inspectors.iter().map(|i| i.channel).collect();
    assert_eq!(forms, [1, 2]);
    let second = r.app.dialogs.open.keys().copied().find(|&id| id != w).unwrap();
    assert_eq!(r.root(second).caption(), "Paxon - Link-Inspektor - Kanal 2");
    assert_eq!(caption(r.root(second), li::PATH), "Keine Verbindung in diesem Kanal");
    assert_eq!(r.root(second).window().unwrap().placement.saved(), Some((124, 74)));
    // figures go to the window of their channel
    r.connect(2, "DB0ABC");
    r.core(CoreEvent::LinkStats {
        request: paxcore::RequestId::default(),
        channel: ch(2),
        stats: Some(stats),
    });
    assert_eq!(caption(r.root(second), li::PATH), "TEST1 > DB0ABC");
    assert_eq!(series(&mut r, li::FRAMES)[0].len(), 2);
    // the menu closes that of the active channel; its place beside the first is not kept
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    assert_eq!(r.h.names().iter().filter(|n| *n == li::FORM).count(), 1);
    assert_eq!(r.app.config.run.windows.link_inspector, config::Position::default());
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(false));
    assert_eq!(r.root(w).caption(), "Paxon - Link-Inspektor - Kanal 1");
    // closed while another channel is active: the menu still tells of that one
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    r.close(w, DialogResult::Cancel);
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(true));
    assert_eq!(r.app.config.run.windows.link_inspector.x, Some(100));
    // the monitor has none
    r.click(main, &button_name(0));
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Enabled"), Some(false));
    // a channel that goes takes its window with it
    let (app, h, forms) = (&mut r.app, &mut r.h, &r.forms);
    h.event(main, AppEvent::Wake, &mut |cx, e| match e {
        AppEvent::Wake => {
            app.channels_changed(cx, 1);
            Flow::Continue
        }
        e => app.on_event(forms, cx, e),
    });
    assert!(r.h.find(li::FORM).is_none() && r.app.ui.inspectors.is_empty());
}

/// The main window is built with the settings of this computer before the core is reached: at
/// the start it gets the channels and the console rows of the core, which may be on another
/// computer with more or fewer (OE9MKV: ten there and eight here, and with every change the
/// window showed one too few).
#[test]
fn the_window_has_the_channels_of_the_core_at_the_start() {
    let fonts = crate::resources::fonts();
    for (here, there) in [(8, 10), (8, 9), (10, 8), (8, 8)] {
        let mut mine = config::Config::default();
        mine.general.channels = here;
        mine.general.console_rows = 500;
        let mut theirs = mine.clone();
        theirs.general.channels = there;
        theirs.general.console_rows = 700;
        theirs.run.windows.main.channel = Some(there);
        let mut r = Rig::on_core(&fonts, &mine, theirs, None);
        let main = r.main;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            r.app.started(cx, super::super::splash::Splash::Off, std::sync::Arc::new(|| {}));
            Flow::Continue
        });
        let has = |r: &mut Rig, n: usize| {
            let root = r.root(main);
            let bar = root.bar(main_win::CHANNEL_BAR).unwrap();
            let buttons: Vec<String> = bar.items.iter().map(|b| b.name.clone()).collect();
            let wanted: Vec<String> = (1..=n).chain([0]).map(button_name).collect();
            assert_eq!(buttons, wanted, "{here} here, {there} there");
            for no in 0..=n {
                let c = root.find(&console_name(no)).unwrap();
                assert!(matches!(&c.kind, Kind::Console(k) if k.rows == 700), "channel {no}");
                assert!(root.find(&input_name(no)).is_some());
            }
            assert!(root.find(&console_name(n + 1)).is_none());
            assert!(root.find(&input_name(n + 1)).is_none());
        };
        let there = there as usize;
        has(&mut r, there);
        // the channel active at the end is one this computer's settings do not have
        assert_eq!(r.app.model.active, there);
        assert!(r.root(main).find(&console_name(there)).unwrap().visible);
        // a change afterwards
        r.core(CoreEvent::Channels { count: there + 1 });
        has(&mut r, there + 1);
        r.core(CoreEvent::Channels { count: there - 1 });
        has(&mut r, there - 1);
    }
}

/// The channel active at the end is active again at the next start; one the settings no
/// longer have is not.
#[test]
fn the_last_channel_is_active_at_the_start() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    let start = |channel: Option<u32>| {
        let mut config = config::Config::default();
        config.run.windows.main.channel = channel;
        let mut r = Rig::with(&fonts, config, Some(path.clone()));
        let (app, main) = (&mut r.app, r.main);
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            app.started(cx, super::super::splash::Splash::Off, std::sync::Arc::new(|| {}));
            Flow::Continue
        });
        r
    };
    let mut r = start(Some(3));
    assert_eq!(r.app.model.active, 3);
    let main = r.main;
    assert!(r.root(main).find(&console_name(3)).unwrap().visible);
    assert!(!r.root(main).find(&console_name(1)).unwrap().visible);
    r.click(main, &button_name(0));
    let Rig { app, mut h, .. } = r;
    app.finish(h.get(main).map(|c| &*c));
    let loaded = config::Config::load(&path).unwrap();
    assert_eq!(loaded.run.windows.main.channel, Some(0));
    // (the rig has 4 channels)
    assert_eq!(start(Some(9)).app.model.active, 1);
    assert_eq!(start(None).app.model.active, 1);
}

/// Closing the main window with connections up asks first when the core would end with it:
/// Cancel keeps it open, Run in the background tells the core to go on running and closes,
/// Exit closes; "Do not ask again" keeps the choice. No question without connections, with a
/// core kept running by its settings or one on another computer.
#[test]
fn closing_with_connections_asks_first() {
    use crate::forms::message_box::id as msg;
    let fonts = crate::resources::fonts();
    let open = |r: &Rig| r.h.find(msg::FORM).is_some();
    let close = |r: &mut Rig| {
        let main = r.main;
        r.close(main, DialogResult::Cancel);
    };
    let answer = |r: &mut Rig, result: DialogResult, again: bool| {
        let d = r.form(msg::FORM);
        crate::controls::set_checked(r.root(d), msg::CHECK, !again);
        r.close(d, result);
    };
    // without connections: it closes
    let mut r = Rig::new(&fonts);
    close(&mut r);
    assert!(!open(&r) && r.h.find(main_win::FORM).is_none());
    // Cancel: stays open, nothing sent; asked again
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0ABC");
    r.connect(3, "DL1ABC");
    r.core.take_sent();
    close(&mut r);
    let d = r.form(msg::FORM);
    let text = caption(r.root(d), msg::MESSAGE);
    assert!(text.contains("2") && text.contains("DB0ABC, DL1ABC"), "{text}");
    answer(&mut r, DialogResult::Cancel, true);
    assert!(r.h.find(main_win::FORM).is_some());
    assert!(!r.core.take_sent().iter().any(|c| matches!(c, Command::KeepRunning {})));
    // File › Exit asks too; in the background, asked again next time
    r.menu(main_win::EXIT_ITEM);
    answer(&mut r, DialogResult::Yes, true);
    assert!(r.h.find(main_win::FORM).is_none(), "{:?}", r.h.names());
    assert!(r.core.take_sent().iter().any(|c| matches!(c, Command::KeepRunning {})));
    assert!(!r.app.config.general.core_keep_running);
    // in the background, not again: the core keeps running from now on
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0ABC");
    close(&mut r);
    answer(&mut r, DialogResult::Yes, false);
    assert!(r.h.find(main_win::FORM).is_none());
    assert!(r.app.config.general.core_keep_running);
    // Exit, not again: no question from now on
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0ABC");
    close(&mut r);
    answer(&mut r, DialogResult::No, false);
    assert!(r.h.find(main_win::FORM).is_none());
    assert!(!r.app.config.general.ask_at_exit);
    assert!(!r.core.take_sent().iter().any(|c| matches!(c, Command::KeepRunning {})));
    // a core kept running anyway, a core on another computer: no question
    let mut c = config::Config::default();
    c.general.core_keep_running = true;
    let mut r = Rig::with(&fonts, c, None);
    r.connect(1, "DB0ABC");
    close(&mut r);
    assert!(!open(&r) && r.h.find(main_win::FORM).is_none());
    // PaxNet keeps it running as well
    let node = config::NodeSettings { call: "DB0ABC".into(), ..Default::default() };
    let devices = vec![config::Device::new(config::DeviceKind::Node(node))];
    let mut r = Rig::with(&fonts, config::Config { devices, ..Default::default() }, None);
    r.connect(1, "DB0ABC");
    close(&mut r);
    assert!(!open(&r) && r.h.find(main_win::FORM).is_none());
    let mut r = Rig::new(&fonts);
    r.core.link.lock().unwrap().as_mut().unwrap().local = false;
    r.connect(1, "DB0ABC");
    close(&mut r);
    assert!(!open(&r) && r.h.find(main_win::FORM).is_none());
}

/// F12: the monitor's console goes up, the stations heard show in its place, asked of the core
/// only meanwhile; a double click opens the connect dialog with the way back to the station.
#[test]
fn stations_heard_below_the_monitor() {
    use paxcore::{HeardSignal, HeardStation, PortInfo, RadioId, RadioPort};
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    config.my_calls = vec![config::MyCall { call: "DG1FAZ".into(), ..Default::default() }];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    let asked = |r: &Rig| -> Vec<u32> {
        let sent = r.core.take_sent().into_iter();
        sent.filter_map(|c| match c {
            Command::Heard { revision, .. } => Some(revision),
            _ => None,
        })
        .collect()
    };
    let shows = |r: &mut Rig| {
        let f = r.root(main);
        [main_win::HEARD, &console_name(0), crate::app::MONITOR_VIEW]
            .map(|n| f.find(n).unwrap().visible)
    };
    r.event(main, AppEvent::Wake);
    assert_eq!((asked(&r), shows(&mut r)), (vec![], [false, true, false]));
    r.click(main, &button_name(0));
    assert_eq!((asked(&r), shows(&mut r)), (vec![0], [true, false, true]));
    r.core(CoreEvent::PortStatus {
        port: PortId(0),
        status: paxcore::DeviceStatus::Ready,
        detail: String::new(),
        info: Some(PortInfo {
            name: "Soundmodem 1200".into(),
            id: "SM".into(),
            ready_text: String::new(),
            ..Default::default()
        }),
    });
    r.app.model.ports.link.insert(PortId(1));
    r.core(CoreEvent::RadioPorts {
        port: PortId(1),
        device_name: "TNC3".into(),
        version: String::new(),
        ports: (0..2)
            .map(|n| RadioPort {
                name: format!("TNC3 Port {n}"),
                handle: RadioId::Port(n),
                id: format!("HM1{n}"),
            })
            .collect(),
        pings: false,
        views: false,
    });
    let station = |call: &str, port, radio, via: &[&str]| HeardStation {
        call: call.into(),
        port: PortId(port),
        radio,
        ago: 0,
        via: via.iter().map(|v| v.to_string()).collect(),
        frames: 12,
        signal: None,
    };
    let mut first = station("DL1ABC-7", 0, 0, &[]);
    first.signal = Some(HeardSignal { level: -12, quality: 87 });
    let mut second = station("DB0XYZ", 1, 1, &["DB0AAA", "DB0BBB"]);
    // a receiver that does not tell the quality
    second.signal = Some(HeardSignal { level: -97, quality: 0 });
    let mut old = station("DB0OLD", 9, 0, &[]);
    old.ago = 200_000;
    let heard = |revision, stations| CoreEvent::Heard {
        request: paxcore::RequestId::default(),
        revision,
        stations,
    };
    r.core(heard(5, Some(vec![first.clone(), second.clone(), old])));
    let cells = |r: &mut Rig, i: usize| {
        r.root(main).find_list(main_win::HEARD).unwrap().rows[i].cells.clone()
    };
    let row = cells(&mut r, 0);
    assert_eq!((row[0].as_str(), row[2].as_str()), ("DL1ABC-7", "Soundmodem 1200"));
    assert_eq!(row[3..], ["direkt", "12", "-12 dB, Güte 87\u{a0}%"]);
    assert_eq!(cells(&mut r, 1)[2..4], ["TNC3 Port 1", "via DB0AAA DB0BBB"]);
    assert_eq!(cells(&mut r, 1)[5], "-97 dB");
    // an old one with its date; its device is gone
    assert!(cells(&mut r, 2)[1].contains(", ") && cells(&mut r, 2)[2].is_empty());
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        let f = r.root(main);
        f.set_outer_size(900, 600, &fonts);
        let h = crate::app::splitters::Heights { output: 250, input: 40, monitor: 150 };
        crate::app::splitters::set_heights(f, &fonts, h);
        for (dark, name) in [(false, "heard.png"), (true, "heard-dark.png")] {
            f.render_as(&fonts, dark).save_png(Path::new(&dir).join(name)).unwrap();
        }
    }

    // the station selected stays so when the order changes; no change changes nothing
    let list = |r: &mut Rig| r.root(main).find_list(main_win::HEARD).unwrap().rows.clone();
    widgets::lists::select_row(r.root(main).find_list_mut(main_win::HEARD).unwrap(), Some(1));
    r.core(heard(6, Some(vec![second, first])));
    let rows = list(&mut r);
    assert!(rows.len() == 2 && rows[0].selected && !rows[1].selected);
    r.core(heard(6, None));
    assert_eq!(list(&mut r), rows);

    r.event(main, AppEvent::Control(Event::DoubleClick(main_win::HEARD.into())));
    let d = r.form(connect::FORM);
    assert_eq!(r.root(d).find(connect::CALL).unwrap().text(), "DB0XYZ DB0BBB DB0AAA");
    r.core.take_sent();
    r.click(d, connect::OK);
    let sent = r.core.take_sent();
    let asked_for = sent.iter().find_map(|c| match c {
        Command::Connect { channel, port, radio, path, .. } => {
            Some((*channel, *port, *radio, path.clone()))
        }
        _ => None,
    });
    let path = "DB0XYZ DB0BBB DB0AAA".to_string();
    assert_eq!(asked_for, Some((None, PortId(1), Some(RadioId::Port(1)), path)));
    r.close(d, DialogResult::Cancel);

    // back to a channel: the console below again, the core is asked no more
    r.click(main, &button_name(1));
    assert_eq!(shows(&mut r), [false, true, false]);
    r.core.take_sent();
    r.event(main, AppEvent::Wake);
    assert_eq!(asked(&r), Vec::<u32>::new());
}
