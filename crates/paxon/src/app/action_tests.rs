//! The actions of the main window driven on the built-in forms, without windows: each menu
//! item as clicked, the dialogs it opens answered as the user would.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use paxcore::{ChannelInfo, Command, ConnStatus, Event as CoreEvent, TransferProgress};
use widgets::input::{Event, Key, Mods};
use widgets::widget::{DialogResult, Kind, ScrollBars, Shortcut};
use widgets::window::{AppEvent, Flow, FormId, Harness};
use widgets::{Control, Fonts};

use super::connect_dlg::ConnectDialog;
use super::fake_core::FakeCore;
use super::ui::{self, Host};
use super::{App, build_main_window, button_name, console_name, input_name};
use crate::Forms;
use paxon::forms::connect::id as connect;
use paxon::forms::device_status::id as dev_status;
use paxon::forms::devices::id as dev;
use paxon::forms::display::id as display;
use paxon::forms::files::id as files;
use paxon::forms::general::id as general;
use paxon::forms::info::id as info;
use paxon::forms::languages::id as languages;
use paxon::forms::main::id as main_win;
use paxon::forms::message_box::id as msg_box;
use paxon::forms::overwrite_append::id as overwrite;
use paxon::forms::remote_commands::id as remote_cmds;
use paxon::forms::send_file::id as send;
use paxon::forms::send_file_parts::id as parts;
use paxon::forms::send_file_templates::id as templates;
use paxon::forms::settings::id as settings;
use paxon::forms::sounds::id as sounds;
use paxon::forms::station_edit::id as station_edit;
use paxon::forms::station_password::id as station_pw;
use paxon::forms::stations::id as stations_win;
use paxon::forms::text_settings::id as text_set;
use paxon::forms::texts::id as texts;

/// What the actions asked of the system.
#[derive(Default)]
struct Calls {
    /// Files the open dialog returns.
    files: Vec<PathBuf>,
    /// The file the save dialog returns.
    save: Option<PathBuf>,
    urls: Vec<String>,
    printed: Vec<String>,
    printed_lines: Vec<Vec<paxon::print::Line>>,
    save_names: Vec<String>,
    beeps: usize,
    /// The file the dialog for one file returns.
    file: Option<PathBuf>,
    /// The folder the folder dialog returns.
    folder: Option<PathBuf>,
    /// The single-file, folder and save dialogs shown: title, start folder, filter.
    dialogs: Vec<(String, PathBuf, String)>,
}

struct Fake(Rc<RefCell<Calls>>);

impl Host for Fake {
    fn pick_files(&mut self, _title: &str, _dir: &Path) -> Vec<PathBuf> {
        self.0.borrow().files.clone()
    }

    fn pick_file(&mut self, title: &str, dir: &Path, filter: &str) -> Option<PathBuf> {
        let mut c = self.0.borrow_mut();
        c.dialogs.push((title.into(), dir.into(), filter.into()));
        c.file.clone()
    }

    fn pick_folder(&mut self, title: &str, dir: &Path) -> Option<PathBuf> {
        let mut c = self.0.borrow_mut();
        c.dialogs.push((title.into(), dir.into(), String::new()));
        c.folder.clone()
    }

    fn pick_save(&mut self, title: &str, dir: &Path, name: &str, filter: &str) -> Option<PathBuf> {
        let mut c = self.0.borrow_mut();
        c.save_names.push(name.to_string());
        c.dialogs.push((title.into(), dir.into(), filter.into()));
        c.save.clone()
    }

    fn open_url(&mut self, url: &str) -> std::io::Result<()> {
        self.0.borrow_mut().urls.push(url.to_string());
        Ok(())
    }

    fn print(&mut self, _title: &str, lines: &[paxon::print::Line]) -> std::io::Result<()> {
        let text: String = lines
            .iter()
            .map(|l| l.iter().map(|(_, t)| t.as_str()).collect::<String>() + "\r\n")
            .collect();
        self.0.borrow_mut().printed.push(text);
        self.0.borrow_mut().printed_lines.push(lines.to_vec());
        Ok(())
    }

    fn beep(&mut self) {
        self.0.borrow_mut().beeps += 1;
    }
}

/// The program with its main window as `run_program` makes them, the system faked.
struct Rig<'f> {
    forms: Forms,
    h: Harness<'f>,
    app: App,
    main: FormId,
    calls: Rc<RefCell<Calls>>,
    /// The core the program runs on: what it was sent, the events for it.
    core: FakeCore,
}

impl<'f> Rig<'f> {
    fn new(fonts: &'f Fonts) -> Rig<'f> {
        Rig::with(fonts, config::Config::default(), None)
    }

    /// With these settings, from the settings file `path` (its folder holds the data).
    fn with(fonts: &'f Fonts, mut config: config::Config, path: Option<PathBuf>) -> Rig<'f> {
        // a test that chooses another language changes only its own thread's
        i18n::isolate_thread();
        let forms = Forms::default();
        config.general.channels = 4;
        let mut form = forms.load(main_win::FORM, fonts).unwrap();
        build_main_window(&mut form, fonts, &config);
        let mut app = App::start(config, path, || {});
        let core = super::fake_core::last();
        let calls = Rc::new(RefCell::new(Calls::default()));
        app.ui.host = Box::new(Fake(calls.clone()));
        let mut h = Harness::new(fonts);
        let main = h.open(form);
        Rig { forms, h, app, main, calls, core }
    }

    fn event(&mut self, id: FormId, e: AppEvent) -> Flow {
        let (app, forms) = (&mut self.app, &self.forms);
        self.h.event(id, e, &mut |cx, e| app.on_event(forms, cx, e))
    }

    fn click(&mut self, id: FormId, name: &str) -> Flow {
        self.event(id, AppEvent::Control(Event::Click(name.into())))
    }

    /// Presses the button `name` as the mouse or the keyboard does: its click, then the close
    /// with the button's dialog result if it has one (`widgets::interact`).
    fn press(&mut self, id: FormId, name: &str) {
        let result = match self.root(id).find(name).map(|c| &c.kind) {
            Some(Kind::Button(b)) => b.dialog_result,
            _ => panic!("{name} is no button"),
        };
        self.click(id, name);
        if result != DialogResult::None {
            self.close(id, result);
        }
    }

    /// Clicks a menu item of the main window.
    fn menu(&mut self, item: &str) {
        let main = self.main;
        self.click(main, item);
    }

    fn close(&mut self, id: FormId, result: DialogResult) {
        self.event(id, AppEvent::Control(Event::Close(result)));
    }

    fn form(&self, name: &str) -> FormId {
        self.h.find(name).unwrap_or_else(|| panic!("{name} not open: {:?}", self.h.names()))
    }

    fn root(&mut self, id: FormId) -> &mut Control {
        self.h.get(id).unwrap()
    }

    /// An event of the core: put into its queue, taken by the program at the `Wake` that
    /// follows, as the core thread would wake it.
    fn core(&mut self, e: CoreEvent) {
        self.core.push(e);
        let main = self.main;
        self.event(main, AppEvent::Wake);
    }

    fn connect(&mut self, channel: usize, call: &str) {
        self.core(CoreEvent::Channel(ChannelInfo {
            channel,
            status: ConnStatus::Connected,
            call: call.into(),
            my_call: "TEST1".into(),
            local_echo: true,
            ..ChannelInfo::default()
        }));
    }

    fn panel(&mut self, i: usize) -> String {
        let main = self.main;
        match &self.root(main).find(main_win::STATUS_BAR).unwrap().kind {
            Kind::StatusBar(panes) => panes[i].caption.clone(),
            _ => String::new(),
        }
    }

    fn action(&mut self, action: &str, prop: &str) -> Option<bool> {
        let main = self.main;
        let item = self.root(main).item_of_action(action)?;
        match prop {
            "Checked" => Some(item.checked),
            "Enabled" => Some(item.enabled),
            _ => panic!("{prop}"),
        }
    }

    fn write_console(&mut self, text: &str) {
        let main = self.main;
        let c = self.root(main).find_mut(&console_name(1)).unwrap();
        c.console.as_mut().unwrap().write(text);
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("paxon-actions-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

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
fn changed_settings_are_written_at_once() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path.clone()));
    r.app.persist();
    assert!(path.is_file(), "the settings of the start");
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    // nothing changed: not written again
    r.app.persist();
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), before);
    // a change is in the file right away, not only at the end
    r.app.config.general.local_echo = !r.app.config.general.local_echo;
    r.app.persist();
    let loaded = config::Config::load(&path).unwrap();
    assert_eq!(loaded.general.local_echo, r.app.config.general.local_echo);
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
    let rows = r.root(main).find(&console_name(1)).unwrap().console.as_ref().unwrap().rows;
    let text = |r: &mut Rig| {
        (0..rows)
            .map(|y| r.root(main).find(&console_name(1)).unwrap().console.as_ref().unwrap().line(y))
            .collect::<String>()
    };
    assert!(text(&mut r).contains("Hallo"));
    r.menu(main_win::CLEAR_CONSOLE_ITEM);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(!text(&mut r).contains("Hallo"));
}

#[test]
fn a_dialog_that_panics_is_closed() {
    struct Panics;
    impl super::dialogs::Dialog for Panics {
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
    assert_eq!(r.calls.borrow().urls, ["https://paxon.app"]);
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
    assert_eq!(r.root(lang).find(languages::LANGUAGE_LIST).unwrap().list.rows.len(), 7);
    // the current language is selected and OK takes it at once
    assert!(r.root(lang).find(languages::OK).unwrap().enabled);
    // not closed without a language
    widgets::lists::select_row(
        &mut r.root(lang).find_mut(languages::LANGUAGE_LIST).unwrap().list,
        None,
    );
    r.close(lang, DialogResult::Cancel);
    r.event(lang, AppEvent::Control(Event::DoubleClick(languages::LANGUAGE_LIST.into())));
    assert_eq!(r.form(languages::FORM), lang);
    widgets::lists::select_row(
        &mut r.root(lang).find_mut(languages::LANGUAGE_LIST).unwrap().list,
        Some(1),
    );
    r.close(lang, DialogResult::Ok);
    assert_eq!(r.app.config.general.language, "EN");
    // at once, without a restart
    assert_eq!(r.h.names(), vec![main_win::FORM.to_string()]);
    assert_eq!(i18n::language(), i18n::Language::English);
}

#[test]
fn the_command_dialog_connects_or_disconnects() {
    use paxon::forms::command::id as command;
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

#[test]
fn device_status_toggles() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    assert!(!r.h.is_modal(ds));
    assert_eq!(r.action(main_win::DEVICE_STATUS, "Checked"), Some(true));
    // only the height can change
    let win = r.root(ds).window().unwrap();
    assert_eq!((win.min_width, win.max_width), (391, 391));
    r.menu(main_win::DEVICE_STATUS_ITEM);
    assert!(r.h.find(dev_status::FORM).is_none());
    assert_eq!(r.action(main_win::DEVICE_STATUS, "Checked"), Some(false));
    // the image of the status bar does the same
    let main = r.main;
    r.click(main, main_win::DEVICE_IMAGE);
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
    let rows = r.root(ds).find(dev_status::DEVICE_LIST).unwrap().list.rows.clone();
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
        let lv = r.root(ds).find_mut(dev_status::DEVICE_LIST).unwrap();
        widgets::lists::select_row(&mut lv.list, Some(row));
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
        channel: 1,
        kind: paxcore::OutputKind::Received,
        text: "Grüße\n".into(),
    });
    r.core(CoreEvent::Output {
        channel: 2,
        kind: paxcore::OutputKind::Received,
        text: "anderer Kanal\n".into(),
    });
    // prompts of the program are not saved
    r.core(CoreEvent::Output {
        channel: 1,
        kind: paxcore::OutputKind::Info,
        text: "<Paxon>: Hinweis\n".into(),
    });
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(r.action(main_win::SAVE, "Checked"), Some(false));
    assert_eq!(std::fs::read(&file).unwrap(), b"Gr\xfc\xdfe\r\n");

    // the file exists: overwrite or append
    r.menu(main_win::SAVE_ITEM);
    let ask = r.form(overwrite::FORM);
    assert!(r.root(ask).find(overwrite::MESSAGE).unwrap().caption().contains("\"kanal.txt\""));
    r.close(ask, DialogResult::No);
    r.core(CoreEvent::Output {
        channel: 1,
        kind: paxcore::OutputKind::Received,
        text: "mehr\n".into(),
    });
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(std::fs::read(&file).unwrap(), b"Gr\xfc\xdfe\r\nmehr\r\n");
    r.menu(main_win::SAVE_ITEM);
    let ask = r.form(overwrite::FORM);
    r.close(ask, DialogResult::Yes);
    r.menu(main_win::SAVE_ITEM);
    assert_eq!(std::fs::read(&file).unwrap(), b"");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn print_sends_the_text() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.write_console("Zeile 1\r\nZeile 2\r\n");
    r.menu(main_win::PRINT_ITEM);
    assert_eq!(r.calls.borrow().printed, vec!["Zeile 1\r\nZeile 2\r\n\r\n".to_string()]);
    // from the last "Connected to" line (gutter image 5) on
    for (text, image) in [("Verbunden 1\r\n", 5), ("a\r\n", 0), ("Verbunden 2\r\n", 5), ("b", 0)] {
        let main = r.main;
        let buf = r.root(main).find_mut(&console_name(1)).unwrap().console.as_mut().unwrap();
        if image > 0 {
            buf.set_gutter_image(buf.cursor_y(), image);
        }
        buf.write(text);
    }
    r.menu(main_win::PRINT_ITEM);
    assert_eq!(r.calls.borrow().printed[1], "Verbunden 2\r\nb\r\n");
    // the colours of the console go to the printer, trailing blanks not
    let main = r.main;
    let buf = r.root(main).find_mut(&console_name(1)).unwrap().console.as_mut().unwrap();
    buf.text_color = 10;
    buf.write("\r\nan ");
    buf.text_color = 1;
    buf.write("ab   ");
    buf.select(0, buf.cursor_y(), 79, buf.cursor_y());
    r.menu(main_win::PRINT_ITEM);
    let lines = r.calls.borrow().printed_lines[2].clone();
    assert_eq!(lines, vec![vec![(10, "an ".to_string()), (1, "ab".to_string())]]);
}

#[test]
fn progress_in_the_status_bar() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "TEST2");
    assert_eq!(r.action(main_win::LOCAL_ECHO, "Enabled"), Some(true));
    assert_eq!(r.action(main_win::CHANGEOVER, "Enabled"), Some(false));
    r.core(CoreEvent::CanCancel { channel: 1, can: true });
    assert_eq!(r.panel(1), "");
    // while the checksum is computed
    r.core(CoreEvent::Transfer {
        channel: 1,
        progress: Some(TransferProgress {
            file_name: "bild.jpg".into(),
            preparing: true,
            ..TransferProgress::default()
        }),
    });
    assert_eq!(r.panel(1), "Warte...");
    r.core(CoreEvent::Transfer {
        channel: 1,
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
    assert_eq!(r.panel(2), "1.20kbit/s");
    let main = r.main;
    assert!(r.root(main).find(main_win::PROGRESS).unwrap().visible);
    assert_eq!(r.root(main).find(main_win::PROGRESS_TEXT).unwrap().caption(), "42.3%");
    r.core(CoreEvent::CanCancel { channel: 1, can: false });
    assert!(!r.root(main).find(main_win::PROGRESS).unwrap().visible);
    assert_eq!(r.panel(2), "");
}

#[test]
fn send_wizard_queues_files() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send");
    let a = dir.join("a.bin");
    std::fs::write(&a, vec![7u8; 40 * 1024]).unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(!r.h.is_modal(w));
    assert_eq!(r.root(w).caption(), "Senden - nicht verbunden");
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 2), "{stack:?}");
    assert!(!ui::enabled(r.root(w), send::DONE));
    assert_eq!(ui::text(r.root(w), send::PROTOCOL_HEADING), "");
    assert_eq!(r.root(w).find(send::PROTOCOL_HEADING).unwrap().caption(), "AutoBin");
    // a second click does not open a second wizard for the channel
    r.menu(main_win::SEND_ITEM);
    assert_eq!(r.h.names().iter().filter(|n| *n == send::FORM).count(), 1);

    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::FILES_PAGE);
    r.click(w, send::ADD_FILE);
    assert_eq!(ui::list_items(r.root(w), send::FILES), vec![a.to_string_lossy().to_string()]);
    r.click(w, send::NEXT);
    // the text page is skipped
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::OPTIONS_PAGE);
    ui::set_checked(r.root(w), send::SPLIT, true);
    r.click(w, send::SPLIT);
    // a size out of range is corrected when the field is left
    for (typed, kept, parts) in [("3", "5", "8"), ("", "5", "8"), ("20000", "10240", "1")] {
        ui::set_text(r.root(w), send::PART_SIZE, typed);
        r.event(w, AppEvent::Control(Event::Change(send::PART_SIZE.into())));
        r.event(w, AppEvent::Control(Event::Exit(send::PART_SIZE.into())));
        assert_eq!(ui::text(r.root(w), send::PART_SIZE), kept);
        let rows = r.root(w).find(send::PARTS).unwrap().list.rows.clone();
        assert_eq!(rows[0].cells[2], parts, "{typed}");
    }
    ui::set_text(r.root(w), send::PART_SIZE, "16");
    r.event(w, AppEvent::Control(Event::Change(send::PART_SIZE.into())));
    let rows = r.root(w).find(send::PARTS).unwrap().list.rows.clone();
    assert_eq!(rows[0].cells, vec!["a.bin", "40 kB", "3", ""]);
    r.click(w, send::BACK);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::FILES_PAGE);

    // connected: Fertigstellen queues the parts and closes the wizard
    r.connect(1, "DB0XYZ");
    assert_eq!(r.root(w).caption(), "Senden - DB0XYZ");
    assert!(ui::enabled(r.root(w), send::DONE));
    r.click(w, send::DONE);
    assert!(r.h.find(send::FORM).is_none());
    // the connection's send queue as the core reports it: the running file and those waiting
    let files = vec!["a.bin.p01".to_string(), "a.bin.p02".to_string(), "a.bin.p03".to_string()];
    r.core(CoreEvent::SendQueue { channel: 1, files: files.clone(), waiting: 2 });
    assert_eq!(r.app.queue_names(1), files);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 0), "{stack:?}");
    // "Alle löschen": only while a file waits behind the one being sent
    assert!(ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.click(w, send::QUEUE_DELETE);
    r.core(CoreEvent::SendQueue { channel: 1, files: files[..1].to_vec(), waiting: 0 });
    assert_eq!(ui::list_items(r.root(w), send::QUEUE), files[..1]);
    assert!(!ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::SendQueue { channel: 1, files: Vec::new(), waiting: 0 });
    let stack = &r.root(w).find(send::QUEUE_PAGES).unwrap().kind;
    assert!(matches!(stack, Kind::Stack(s) if s.page_index == 1), "{stack:?}");
    assert!(!ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::SendQueue { channel: 1, files: files.clone(), waiting: 2 });
    assert!(ui::enabled(r.root(w), send::QUEUE_DELETE));
    r.core(CoreEvent::Channel(ChannelInfo {
        channel: 1,
        status: ConnStatus::Disconnected,
        ..ChannelInfo::default()
    }));
    assert!(r.app.queue_names(1).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// Signing runs on another thread: meanwhile the windows take no input and the wizard cannot
/// be closed; the result is taken when it ends, the wizard closes if all went well.
#[test]
fn send_wizard_waits_for_signing() {
    use super::sendfile_dlg::Made;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0XYZ");
    let main = r.main;
    for ok in [false, true] {
        r.menu(main_win::SEND_ITEM);
        let w = r.form(send::FORM);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let mut wait = Some(wait);
        let app = &mut r.app;
        r.h.event(w, AppEvent::Wake, &mut |cx, _| {
            let wait = wait.take().unwrap();
            app.start_signing(cx, w, move || {
                let _ = wait.recv();
                Made::Text(if ok {
                    Ok(transfer::SendJob::memory(
                        b"x".to_vec(),
                        Vec::new(),
                        transfer::Protocol::Text,
                    ))
                } else {
                    Err(paxon::sendfile::SendError::Prepare(transfer::PrepareError::Io(
                        std::io::Error::other("kaputt"),
                    )))
                })
            });
            Flow::Continue
        });
        assert!(!r.root(main).enabled && !r.root(w).enabled);
        r.close(w, DialogResult::Cancel);
        assert!(r.h.find(send::FORM).is_some());
        assert_eq!(r.event(main, AppEvent::KeyDown(Key::Enter, Mods::default())), Flow::UsedUp);
        r.event(main, AppEvent::Wake);
        assert!(r.app.ui.signing.is_some());
        go.send(()).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while r.app.ui.signing.is_some() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(5));
            r.event(main, AppEvent::Wake);
        }
        assert!(r.app.ui.signing.is_none());
        assert!(r.root(main).enabled);
        if ok {
            assert!(r.h.find(send::FORM).is_none());
        } else {
            assert!(r.root(w).enabled);
            let msg = r.form(msg_box::FORM);
            assert_eq!(r.root(msg).find(msg_box::MESSAGE).unwrap().caption(), "kaputt");
            r.close(msg, DialogResult::Ok);
            r.close(w, DialogResult::Cancel);
            assert!(r.h.find(send::FORM).is_none());
        }
    }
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

/// The send wizard opens without waiting for gpg; the keys come to its PGP page when gpg has
/// answered.
#[test]
fn send_wizard_opens_before_gpg_has_answered() {
    use super::sendfile_dlg::PgpKeys;
    use std::sync::{Condvar, Mutex};
    static GATE: Mutex<bool> = Mutex::new(false);
    static OPENED: Condvar = Condvar::new();
    fn slow_gpg() -> PgpKeys {
        let mut open = GATE.lock().unwrap();
        while !*open {
            open = OPENED.wait(open).unwrap();
        }
        PgpKeys {
            info: Some("gpg (GnuPG) 2.4".into()),
            keys: Some(vec![
                ("Erika <erika@example.org>".into(), "AAAA".into()),
                ("Max <max@example.org>".into(), "BBBB".into()),
            ]),
        }
    }
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.app.ui.ask_gpg = slow_gpg;
    r.app.config.extended.pgp.key = "BBBB".into();
    // gpg has not answered: the wizard is open all the same, as without gpg
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_checked(r.root(w), send::SEND_FILES, false);
    ui::set_checked(r.root(w), send::SEND_TEXT, true);
    r.click(w, send::SEND_TEXT);
    r.event(main, AppEvent::Wake);
    assert!(!ui::enabled(r.root(w), send::PGP_SIGN));
    assert!(ui::list_items(r.root(w), send::PGP_KEY).is_empty());
    *GATE.lock().unwrap() = true;
    OPENED.notify_all();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !ui::enabled(r.root(w), send::PGP_SIGN) && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
    assert!(ui::enabled(r.root(w), send::PGP_SIGN), "text may be signed");
    assert_eq!(r.root(w).find(send::PGP_INFO).unwrap().caption(), "gpg (GnuPG) 2.4");
    assert_eq!(ui::list_items(r.root(w), send::PGP_KEY).len(), 2);
    assert_eq!(r.root(w).find(send::PGP_KEY).unwrap().selected(), Some(1));
}

/// The connection ends while a text is signed: nothing is sent, so the wizard says so and
/// stays open with the text.
#[test]
fn send_wizard_stays_open_when_the_connection_has_gone() {
    use super::sendfile_dlg::Made;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.connect(1, "DB0XYZ");
    let main = r.main;
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_text(r.root(w), send::TEXT, "Hallo");
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let mut wait = Some(wait);
    let app = &mut r.app;
    r.h.event(w, AppEvent::Wake, &mut |cx, _| {
        let wait = wait.take().unwrap();
        app.start_signing(cx, w, move || {
            let _ = wait.recv();
            Made::Text(Ok(transfer::SendJob::memory(
                b"x".to_vec(),
                Vec::new(),
                transfer::Protocol::Text,
            )))
        });
        Flow::Continue
    });
    r.core(CoreEvent::Channel(ChannelInfo {
        channel: 1,
        status: ConnStatus::Disconnected,
        ..ChannelInfo::default()
    }));
    go.send(()).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while r.app.ui.signing.is_some() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
        r.event(main, AppEvent::Wake);
    }
    assert!(r.app.ui.signing.is_none());
    assert!(r.h.find(send::FORM).is_some(), "the wizard stays open");
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Der Kanal ist nicht verbunden."
    );
    r.close(msg, DialogResult::Ok);
    assert_eq!(ui::text(r.root(w), send::TEXT), "Hallo");
}

/// The same for files: none counts as sent, they stay in the list.
#[test]
fn send_wizard_keeps_the_files_when_the_connection_has_gone() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-gone");
    let (a, b) = (dir.join("eins.bin"), dir.join("zwei.bin"));
    std::fs::write(&a, b"1").unwrap();
    std::fs::write(&b, b"2").unwrap();
    r.calls.borrow_mut().files = vec![a.clone(), b.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    let listed = ui::list_items(r.root(w), send::FILES);
    assert_eq!(listed.len(), 2);
    // not connected (the button is disabled then; the connection may also end in between)
    r.click(w, send::DONE);
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Der Kanal ist nicht verbunden."
    );
    r.close(msg, DialogResult::Ok);
    assert!(r.h.find(msg_box::FORM).is_none(), "one message, not one per file");
    assert!(r.h.find(send::FORM).is_some());
    assert_eq!(ui::list_items(r.root(w), send::FILES), listed);
    let _ = std::fs::remove_dir_all(dir);
}

/// Files whose names differ only in case are two files where the system tells them apart,
/// and one file listed once where it does not.
#[test]
fn send_wizard_tells_files_apart_as_the_system_does() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-case");
    let (upper, lower) = (dir.join("A.txt"), dir.join("a.txt"));
    std::fs::write(&upper, b"1").unwrap();
    std::fs::write(&lower, b"22").unwrap();
    r.calls.borrow_mut().files = vec![upper.clone(), lower.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    // picked again: nothing new
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    let files: Vec<PathBuf> = r
        .app
        .dialogs
        .get_mut::<super::sendfile_dlg::SendDialog>(w)
        .unwrap()
        .files
        .iter()
        .map(|e| e.path.clone())
        .collect();
    if cfg!(windows) {
        assert_eq!(files, [upper]);
    } else {
        assert_eq!(files.len(), 2, "{files:?}");
        assert!(files.contains(&upper) && files.contains(&lower), "{files:?}");
    }
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), files.len());
    let _ = std::fs::remove_dir_all(dir);
}

/// A file that cannot be opened is asked about, one message per file: "Ja" tries it again,
/// "Nein" leaves it out (and the dialog closes as nothing failed).
#[test]
fn send_wizard_asks_again_for_a_file_that_cannot_be_opened() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-errors");
    let (a, b) = (dir.join("eins.bin"), dir.join("zwei.bin"));
    std::fs::write(&a, b"1").unwrap();
    std::fs::write(&b, b"2").unwrap();
    r.calls.borrow_mut().files = vec![a.clone(), b.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, send::NEXT);
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    std::fs::remove_file(&a).unwrap();
    std::fs::remove_file(&b).unwrap();
    r.connect(1, "DB0XYZ");
    r.click(w, send::DONE);
    let question = |r: &mut Rig| {
        let msg = r.form(msg_box::FORM);
        let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
        assert_eq!(text, "Datei konnte nicht geöffnet werden. Noch einmal versuchen?");
        assert_eq!(r.root(msg).caption(), "Fehler");
        msg
    };
    // still missing: asked again
    let msg = question(&mut r);
    r.close(msg, DialogResult::Yes);
    let msg = question(&mut r);
    // there now: queued, the next file is asked about
    std::fs::write(&a, b"1").unwrap();
    r.close(msg, DialogResult::Yes);
    let msg = question(&mut r);
    assert!(r.h.find(send::FORM).is_some());
    r.close(msg, DialogResult::No);
    assert!(r.h.find(msg_box::FORM).is_none());
    assert!(r.h.find(send::FORM).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn send_wizard_starts_with_the_bin_mode_of_the_connection() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.core(CoreEvent::Channel(ChannelInfo {
        channel: 1,
        status: ConnStatus::Connected,
        call: "DB0XYZ".into(),
        bin_mode: paxcore::BinMode::Didadit,
        ..ChannelInfo::default()
    }));
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    assert!(ui::checked(r.root(w), send::PROTOCOL_DIDADIT));
    assert!(!ui::checked(r.root(w), send::PROTOCOL_AUTOBIN));
    assert_eq!(r.root(w).find(send::PROTOCOL_HEADING).unwrap().caption(), "Didadit");
}

#[test]
fn send_wizard_text_and_templates() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    ui::set_checked(r.root(w), send::SEND_FILES, false);
    ui::set_checked(r.root(w), send::SEND_TEXT, true);
    r.click(w, send::SEND_TEXT);
    assert!(ui::checked(r.root(w), send::PROTOCOL_TEXT));
    assert!(!ui::enabled(r.root(w), send::PROTOCOL_DIDADIT));
    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::TEXT_PAGE);
    // Zeilenumbruch: the text wraps in the field, with the vertical bar only
    let memo = |r: &mut Rig| match &r.root(w).find(send::TEXT).unwrap().kind {
        Kind::Edit(e) => (e.word_wrap, e.scroll_bars),
        k => panic!("{k:?}"),
    };
    assert_eq!(memo(&mut r), (true, ScrollBars::Vertical));
    ui::set_checked(r.root(w), send::TEXT_WORD_WRAP, false);
    r.click(w, send::TEXT_WORD_WRAP);
    assert_eq!(memo(&mut r), (false, ScrollBars::Both));
    ui::set_text(r.root(w), send::TEXT, "Hallo");
    r.event(w, AppEvent::Control(Event::Change(send::TEXT.into())));
    // closing asks before the text is lost: Cancel (Click, then its DialogResult) ...
    r.click(w, send::CANCEL);
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    assert_eq!(
        r.root(msg).find(msg_box::MESSAGE).unwrap().caption(),
        "Texteingabe wirklich abbrechen?"
    );
    r.close(msg, DialogResult::No);
    assert!(r.h.find(send::FORM).is_some());
    // ... and the frame's [X] or Alt+F4
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::No);
    assert!(r.h.find(send::FORM).is_some());

    // the mailbox texts and their templates
    r.click(w, send::NEXT);
    ui::set_checked(r.root(w), send::SEND_TEXT_AFTER, true);
    r.click(w, send::SEND_TEXT_AFTER);
    assert!(ui::enabled(r.root(w), send::TEMPLATES_AFTER));
    r.click(w, send::TEMPLATES_AFTER);
    r.click(w, &format!("{}1", send::TEMPLATE_AFTER_PREFIX));
    assert_eq!(ui::text(r.root(w), send::TEXT_AFTER), "NNNN\n");
    r.click(w, &format!("{}{}", send::TEMPLATE_AFTER_PREFIX, send::TEMPLATE_EDIT));
    let t = r.form(templates::FORM);
    // the help on the placeholders, the first template selected and shown
    let rich = &r.root(t).find(templates::HELP).unwrap().kind;
    assert!(matches!(rich, Kind::Edit(e) if e.rich_text.as_ref().unwrap().contains("%o")));
    let lv = &r.root(t).find(templates::TEMPLATES).unwrap().list;
    assert_eq!(lv.rows.len(), 4);
    assert_eq!(widgets::lists::selected_row(lv), Some(0));
    assert_eq!(lv.rows[1].cells[0], "NNNN ");
    let first = r.app.config.templates.send_text_after.items[0].replace("\r\n", "\n");
    assert_eq!(ui::text(r.root(t), templates::TEXT), first);
    assert!(ui::enabled(r.root(t), templates::TEXT));
    if let Some(dir) = std::env::var_os("PAXON_TEST_PNG") {
        r.root(t)
            .render(&fonts)
            .save_png(std::path::Path::new(&dir).join("templates.png"))
            .unwrap();
    }
    // removing a template selects the one that moves up into its place, or the one before
    // when the last one goes
    let items = r.app.config.templates.send_text_after.items.clone();
    for (select, selected, shown) in [(1, 1, 2), (2, 1, 2)] {
        let lv = &mut r.root(t).find_mut(templates::TEMPLATES).unwrap().list;
        widgets::lists::select_row(lv, Some(select));
        r.event(t, AppEvent::Control(Event::Change(templates::TEMPLATES.into())));
        r.click(t, templates::REMOVE);
        let lv = &r.root(t).find(templates::TEMPLATES).unwrap().list;
        assert_eq!(widgets::lists::selected_row(lv), Some(selected));
        assert_eq!(ui::text(r.root(t), templates::TEXT), items[shown].replace("\r\n", "\n"));
        assert!(ui::enabled(r.root(t), templates::TEXT));
    }
    assert_eq!(r.root(t).find(templates::TEMPLATES).unwrap().list.rows.len(), 2);
    // an empty template is not kept
    r.click(t, templates::ADD);
    r.click(t, templates::ADD);
    ui::set_text(r.root(t), templates::TEXT, "73 de TEST1");
    r.event(t, AppEvent::Control(Event::Change(templates::TEXT.into())));
    r.close(t, DialogResult::Ok);
    assert_eq!(
        r.app.config.templates.send_text_after.items.last().map(String::as_str),
        Some("73 de TEST1")
    );
    assert_eq!(r.app.config.templates.send_text_after.items.len(), 3);

    r.click(w, send::CANCEL);
    r.close(w, DialogResult::Cancel);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.h.find(send::FORM).is_none());
}

/// The part selection: Space and the right button on a caption toggle all selected parts.
#[test]
fn parts_selection_toggles_the_selected_parts() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let mut f = r.forms.load(parts::FORM, &fonts).unwrap();
    f.window_mut().unwrap().key_preview = true;
    if let Some(lv) = f.find_mut(parts::PARTS) {
        lv.list.rows = (1..=4)
            .map(|n| {
                let mut row = widgets::lists::Row::new([format!("Teil {n:03}")]);
                row.state = 1;
                row.selected = n == 2 || n == 3;
                row
            })
            .collect();
    }
    let p = r.h.open(f);
    r.app.dialogs.add(p, super::sendfile_dlg::PartsDialog { owner: p, file: 0 });
    r.root(p).layout(&fonts);
    assert!(r.h.set_focus(p, parts::PARTS));
    let states = |r: &mut Rig| -> Vec<u8> {
        r.root(p).find(parts::PARTS).unwrap().list.rows.iter().map(|x| x.state).collect()
    };
    let none = Mods::default();
    assert_eq!(r.event(p, AppEvent::KeyDown(Key::Space, none)), Flow::UsedUp);
    assert_eq!(states(&mut r), [1, 0, 0, 1]);
    // one of them unchecked: both checked
    r.root(p).find_mut(parts::PARTS).unwrap().list.rows[1].state = 1;
    r.event(p, AppEvent::KeyDown(Key::Space, none));
    assert_eq!(states(&mut r), [1, 1, 1, 1]);

    // the right button on the caption of the third part, then right of it
    let lv = r.root(p).find(parts::PARTS).unwrap();
    let rect = lv.rect;
    let Kind::ListView(view) = &lv.kind else { panic!("a list view") };
    let label = |x: i32, y: i32| {
        widgets::lists::listview_label_at(
            view,
            &lv.ui,
            &lv.list,
            rect,
            &lv.face(&fonts),
            &fonts.assets(),
            x,
            y,
        )
    };
    let (x, y) = (rect.x..rect.right())
        .flat_map(|x| (rect.y..rect.bottom()).map(move |y| (x, y)))
        .find(|&(x, y)| label(x, y) == Some(2))
        .expect("caption of part 3");
    let beside = (x..rect.right()).find(|&bx| label(bx, y).is_none()).unwrap() + 20;
    let right = |x, y| AppEvent::Control(Event::RightMouseDown(parts::PARTS.into(), x, y));
    r.event(p, right(x + 2, y));
    assert_eq!(states(&mut r), [1, 0, 0, 1]);
    r.event(p, right(beside, y));
    assert_eq!(states(&mut r), [1, 0, 0, 1]);
}

#[test]
fn station_database_add_and_remove() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    assert!(!r.h.is_modal(s));
    // no station: its texts, sounds and remote commands cannot be set
    let pages = [texts::TEXT, texts::TEXT_KIND, sounds::EVENT, sounds::OWN_SOUND];
    let all = |r: &mut Rig, on: bool| pages.iter().all(|&n| ui::enabled(r.root(s), n) == on);
    assert!(all(&mut r, false));
    assert!(!ui::enabled(r.root(s), remote_cmds::COMMANDS));
    r.click(s, stations_win::ADD_CALLSIGN);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0abc");
    r.close(e, DialogResult::Ok);
    assert!(r.app.shared.db().get("DB0ABC").is_some());
    let rows = r.root(s).find(stations_win::CALLSIGNS).unwrap().list.rows.clone();
    assert!(rows.iter().any(|row| row.cells[0] == "DB0ABC"));
    // a station: they can, the sound only once the station has a sound of its own
    assert!(all(&mut r, true));
    assert!(ui::enabled(r.root(s), remote_cmds::COMMANDS));
    assert!(!ui::enabled(r.root(s), sounds::SOUND_NONE));
    ui::set_text(r.root(s), stations_win::NAME, "Testdigi");
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::No);
    assert!(r.app.shared.db().get("DB0ABC").is_some());
    // the name typed is kept when the dialog closes
    r.click(s, stations_win::CLOSE);
    assert_eq!(r.app.shared.db().name("DB0ABC"), "Testdigi");
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.app.shared.db().get("DB0ABC").is_none());
}

#[test]
fn station_database_keys_and_new_stations() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.shared.db().add("DB0OLD").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    // Ins in the list: a new station; an invalid callsign is reported and the dialog opens
    // again with the input
    let none = Mods::default();
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Insert, none)), Flow::UsedUp);
    let e = r.form(station_edit::FORM);
    ui::set_text(r.root(e), station_edit::CALL, "db0 x");
    r.close(e, DialogResult::Ok);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    let e = r.form(station_edit::FORM);
    assert_eq!(ui::text(r.root(e), station_edit::CALL), "db0 x");
    // a blank before or after the callsign makes it invalid as well
    ui::set_text(r.root(e), station_edit::CALL, "db0old ");
    r.close(e, DialogResult::Ok);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Ok);
    let e = r.form(station_edit::FORM);
    assert_eq!(ui::text(r.root(e), station_edit::CALL), "db0old ");
    // a station of the list is selected without a message
    ui::set_text(r.root(e), station_edit::CALL, "db0old");
    r.close(e, DialogResult::Ok);
    assert!(r.h.find(msg_box::FORM).is_none());
    let lv = &r.root(s).find(stations_win::CALLSIGNS).unwrap().list;
    let sel = widgets::lists::selected_row(lv).unwrap();
    assert_eq!(lv.rows[sel].cells[0], "DB0OLD");
    // Del asks before the station is removed; other keys and other controls are left alone
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Char('x'), none)), Flow::Continue);
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Delete, none)), Flow::UsedUp);
    let msg = r.form(msg_box::FORM);
    r.close(msg, DialogResult::Yes);
    assert!(r.app.shared.db().get("DB0OLD").is_none());
    assert!(r.h.set_focus(s, stations_win::CLOSE));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Delete, none)), Flow::Continue);
}

#[test]
fn station_database_password_list_double_click() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.shared.db().add("DB0PW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    // without a selection a double click adds a password
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "");
    assert_eq!(r.root(p).caption(), "Passwort hinzufügen...");
    assert!(r.root(p).find(station_pw::MY_CALL).unwrap().enabled);
    // the own callsign is stored as typed, a blank included
    ui::set_text(r.root(p), station_pw::MY_CALL, "dl1test ");
    ui::set_text(r.root(p), station_pw::PASSWORD, "geheim");
    r.close(p, DialogResult::Ok);
    let stored = r.app.shared.db().get("DB0PW").unwrap().passwords_sorted()[0].key.clone();
    assert_eq!(stored.my_call, "DL1TEST ");
    // with one it edits that password
    let lv = r.root(s).find_mut(stations_win::PASSWORDS).unwrap();
    assert_eq!(lv.list.rows.len(), 1);
    widgets::lists::select_row(&mut lv.list, Some(0));
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "geheim");
    assert_eq!(r.root(p).caption(), "Passwort bearbeiten...");
    assert!(!r.root(p).find(station_pw::MY_CALL).unwrap().enabled);
}

/// "Bearbeiten" opens the password and leaves the station database open.
#[test]
fn station_database_edit_password_button_keeps_the_window() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.shared.db().add("DB0PW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    r.event(s, AppEvent::Control(Event::DoubleClick(stations_win::PASSWORDS.into())));
    let p = r.form(station_pw::FORM);
    ui::set_text(r.root(p), station_pw::MY_CALL, "DL1TEST");
    ui::set_text(r.root(p), station_pw::PASSWORD, "geheim");
    r.close(p, DialogResult::Ok);
    let lv = r.root(s).find_mut(stations_win::PASSWORDS).unwrap();
    widgets::lists::select_row(&mut lv.list, Some(0));
    r.event(s, AppEvent::Control(Event::Change(stations_win::PASSWORDS.into())));
    assert!(ui::enabled(r.root(s), stations_win::EDIT_PASSWORD));
    r.press(s, stations_win::EDIT_PASSWORD);
    assert!(r.h.find(stations_win::FORM).is_some(), "the station database stays open");
    let p = r.form(station_pw::FORM);
    assert_eq!(ui::text(r.root(p), station_pw::PASSWORD), "geheim");
}

#[test]
fn station_database_texts_sounds_and_remote_commands() {
    use widgets::lists;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.shared.db().add("DB0ABC").unwrap();
    r.app.shared.db().add("DL1XYZ").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let change = |r: &mut Rig, n: &str| {
        r.event(s, AppEvent::Control(Event::Change(n.into())));
    };
    // the forms are on their pages, without the kinds only the settings have
    let kinds = paxon::controls::items(r.root(s), texts::TEXT_KIND);
    assert_eq!(kinds.len(), 13);
    assert!(r.root(s).find(stations_win::TEXTS_PAGE).unwrap().find(texts::TEXT).is_some());
    assert!(
        r.root(s).find(stations_win::SOUNDS_PAGE).unwrap().find(sounds::OWN_SOUND).unwrap().visible
    );
    let events = paxon::controls::items(r.root(s), sounds::EVENT);
    assert_eq!(events.len(), 14);
    // a station without settings: no texts of its own, the sounds and commands as set globally
    assert!(ui::checked(r.root(s), texts::DEFAULT_TEXT_FIRST));
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    assert!(!ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(!ui::enabled(r.root(s), sounds::SOUND_NONE));
    let rows = r.root(s).find(remote_cmds::COMMANDS).unwrap().list.rows.clone();
    assert!(rows.iter().all(|row| row.state >= 2));

    // a greeting of its own, the second text block after the global one
    ui::set_text(r.root(s), texts::TEXT, "Hallo %n\n");
    ui::set_checked(r.root(s), texts::DEFAULT_TEXT_FIRST, false);
    paxon::controls::set_selected(r.root(s), texts::TEXT_KIND, Some(5));
    change(&mut r, texts::TEXT_KIND);
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    ui::set_text(r.root(s), texts::TEXT, "Block 2");
    // a sound of its own for "connected (outgoing)": the PC speaker
    paxon::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    change(&mut r, sounds::EVENT);
    ui::set_checked(r.root(s), sounds::OWN_SOUND, true);
    r.click(s, sounds::OWN_SOUND);
    assert!(ui::enabled(r.root(s), sounds::SOUND_NONE));
    for (n, on) in
        [(sounds::SOUND_NONE, false), (sounds::SOUND_PC_SPEAKER, true), (sounds::SOUND_WAVE, false)]
    {
        ui::set_checked(r.root(s), n, on);
    }
    r.click(s, sounds::SOUND_PC_SPEAKER);
    // remote commands: the first one denied, the second one granted
    {
        let lv = r.root(s).find_mut(remote_cmds::COMMANDS).unwrap();
        lv.list.rows[0].state = 0;
        lv.list.rows[1].state = 1;
    }
    let (first, second) = (rows[0].cells[0].clone(), rows[1].cells[0].clone());

    // the next station: the first one is stored
    {
        let lv = r.root(s).find_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(&mut lv.list, Some(1));
    }
    change(&mut r, stations_win::CALLSIGNS);
    {
        let db = r.app.shared.db();
        let e = db.get("DB0ABC").unwrap();
        assert_eq!(
            e.text(0),
            stationdb::TextSetting { default_before: false, text: "Hallo %n\r".into() }
        );
        assert_eq!(
            e.text(6),
            stationdb::TextSetting { default_before: true, text: "Block 2".into() }
        );
        assert!(!e.texts.contains_key(&1));
        assert_eq!(e.sound(1).map(|s| s.signal), Some(2));
        assert!(e.sound(0).is_none());
        assert_eq!(e.remote_command(&first), Some(false));
        assert_eq!(e.remote_command(&second), Some(true));
        assert_eq!(e.remote_commands.len(), 2);
        assert!(db.get("DL1XYZ").unwrap().texts.is_empty());
    }
    // the second station shows its own (none)
    assert_eq!(ui::text(r.root(s), texts::TEXT), "");
    assert!(!ui::checked(r.root(s), sounds::OWN_SOUND));
    // back to the first: its settings
    {
        let lv = r.root(s).find_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(&mut lv.list, Some(0));
    }
    change(&mut r, stations_win::CALLSIGNS);
    assert_eq!(ui::text(r.root(s), texts::TEXT), "Block 2");
    assert!(ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));
    // the sound back to the global one; closed with [X] it is stored
    ui::set_checked(r.root(s), sounds::OWN_SOUND, false);
    r.click(s, sounds::OWN_SOUND);
    r.close(s, DialogResult::Cancel);
    assert!(r.h.find(stations_win::FORM).is_none());
    assert!(r.app.shared.db().get("DB0ABC").unwrap().sounds.is_empty());
}

#[test]
fn settings_link_opens_the_station_database() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let settings = r.form(settings::FORM);
    assert!(r.root(settings).find(text_set::DATABASE_LINK).is_some());
    r.click(settings, text_set::DATABASE_LINK);
    let s = r.form(stations_win::FORM);
    assert!(!r.h.is_modal(s));
    // owned by the main window: it stays when the settings close
    r.close(settings, DialogResult::Cancel);
    assert!(r.h.find(settings::FORM).is_none());
    assert_eq!(r.h.find(stations_win::FORM), Some(s));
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
    enter(&mut r, super::input_name(1));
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
    enter(&mut r, super::MONITOR_VIEW.into());
    assert_eq!(state(&mut r), [false, true, false, false]);
}

#[test]
fn database_check_at_the_start() {
    let fonts = crate::resources::fonts();
    let dir = temp_dir("dbcheck");
    let db_dir = dir.join("Database");
    std::fs::create_dir_all(&db_dir).unwrap();
    let native = db_dir.join(stationdb::NATIVE_FILE);
    std::fs::write(
        &native,
        "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[{\"call\":\"DL1ABC\"}]}",
    )
    .unwrap();
    // "Stationsdatenbank reparieren" asked for: the file is written anew, the flag cleared
    let mut config = config::Config::default();
    config.run.state.force_database_check = true;
    let mut r = Rig::with(&fonts, config, Some(dir.join("paxon.toml")));
    assert!(!r.app.config.run.state.force_database_check);
    assert_eq!(std::fs::read_to_string(&native).unwrap(), r.app.shared.db().to_json());
    let main = r.main;
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());
    std::mem::drop(r);
    // a damaged file: set aside, reported over the main window once it runs
    std::fs::write(&native, "{kaputt").unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.contains(&native.display().to_string()), "{text}");
    r.close(msg, DialogResult::Ok);
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none());
    std::mem::drop(r);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unreadable_database_ends_the_start() {
    let fonts = crate::resources::fonts();
    let dir = temp_dir("dbfatal");
    std::fs::create_dir_all(&dir).unwrap();
    // "Database" is a file: the database cannot be opened
    std::fs::write(dir.join("Database"), "keine Datei").unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let main = r.main;
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).unwrap().caption().to_string();
    assert!(text.starts_with("Fehler beim Öffnen der Datenbank. ("), "{text}");
    r.close(msg, DialogResult::Ok);
    assert!(r.h.find(main_win::FORM).is_none(), "the program ends");
    r.app.persist();
    assert!(!dir.join("paxon.toml").exists(), "no settings written");
    std::mem::drop(r);
    let _ = std::fs::remove_dir_all(&dir);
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
    assert!(!r.root(main).find(&console_name(1)).unwrap().console.as_ref().unwrap().at_bottom());
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::End, ctrl)), Flow::UsedUp);
    assert!(r.root(main).find(&console_name(1)).unwrap().console.as_ref().unwrap().at_bottom());
    // Ctrl+1 without a connection sends nothing
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('1'), ctrl)), Flow::UsedUp);
    // Ctrl+Shift+digit puts the text block into the input line, also without a connection
    r.app.shared.update_settings(|s| {
        s.texts.text_2 = "Hallo %N".into();
        s.texts.text_0 = "73".into();
    });
    let shift = Mods { ctrl: true, shift: true, ..Mods::default() };
    let input = |r: &mut Rig| {
        r.root(main)
            .find(&crate::app::input_name(1))
            .unwrap()
            .input
            .as_ref()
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
            r.core(CoreEvent::BoxListLine { channel: 1 });
        }
    }
    let buf = |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console.clone().unwrap();
    let b = buf(&mut r);
    let row = |t: &str| (0..b.rows).find(|&y| b.line(y).starts_with(t)).unwrap() as i32;
    let (a, z) = (row("12 "), row("13 "));
    let image = |r: &mut Rig, y: i32| buf(r).header(y).unwrap().image;
    assert_eq!((image(&mut r, a), image(&mut r, z), image(&mut r, row("Board"))), (4, 4, 0));

    // F11 in the input line: the console with the caret on the last list line
    let focused = |r: &mut Rig, n: &str| r.root(main).find(n).unwrap().ui.focused;
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::F(11), Mods::default())), Flow::UsedUp);
    assert!(focused(&mut r, &console_name(1)));
    let v = {
        let c = r.root(main).find(&console_name(1)).unwrap();
        widgets::console::View::new(widgets::Rect::new(0, 0, c.rect.w, c.rect.h), &c.face(&fonts))
    };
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
            .console
            .as_mut()
            .unwrap()
            .move_caret(&v, 0, y);
    };
    caret_to(&mut r, a);
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Space, Mods::default())), Flow::UsedUp);
    assert_eq!(image(&mut r, a), 3);
    // other letters beep and go on
    assert_eq!(r.event(main, AppEvent::KeyDown(Key::Char('x'), Mods::default())), Flow::Continue);
    assert_eq!(r.calls.borrow().beeps, 1);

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
fn settings_choose_folders_sounds_and_schemes() {
    use i18n::{sounds as S, tr};
    let fonts = crate::resources::fonts();
    let dir = temp_dir("schemes");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let sound = dir.join("Sound");
    // the supplied schemes next to the default sounds
    assert!(sound.join("Default Wave.pxs").is_file());
    assert!(sound.join("Default").join("Paxon Ring.wav").is_file());
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    // the texts, remote commands and sounds forms are on their pages once: a second, empty copy
    // would cover the filled one
    fn count(c: &widgets::Control, name: &str) -> usize {
        usize::from(c.name == name) + c.children.iter().map(|k| count(k, name)).sum::<usize>()
    }
    for name in [texts::TEXT, remote_cmds::COMMANDS, sounds::EVENT] {
        assert_eq!(count(r.root(s), name), 1, "{name}");
    }

    // Dateien: the folder dialog starts at the edit's folder and fills it in
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, &dir.to_string_lossy());
    let chosen = dir.join("Empfang");
    r.calls.borrow_mut().folder = Some(chosen.clone());
    r.click(s, files::RECEIVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(i18n::files::FOLDER_FOR_DOWNLOADED_FILES).to_string(),
            dir.clone(),
            String::new()
        ))
    );
    assert_eq!(ui::text(r.root(s), files::RECEIVE_FOLDER), chosen.to_string_lossy());
    // cancelled: the edit stays
    r.calls.borrow_mut().folder = None;
    r.click(s, files::REMOTE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().unwrap().0,
        tr!(i18n::files::FOLDER_FOR_REMOTE_FILES)
    );
    // (it shows the default folder)
    let remote = paxon::ext::Folders::new(&config::Files::default(), None).remote;
    assert_eq!(ui::text(r.root(s), files::REMOTE_FOLDER), remote.to_string_lossy());

    // Klänge: one wave file, filtered, from the folder of the sounds
    let change = |r: &mut Rig, n: &str| {
        r.event(s, AppEvent::Control(Event::Change(n.into())));
    };
    paxon::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    change(&mut r, sounds::EVENT);
    let wav = sound.join("Default").join("Paxon Ring.wav");
    r.calls.borrow_mut().file = Some(wav.clone());
    r.click(s, sounds::WAVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::OPEN_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::OPEN_DIALOG_FILTER).to_string()
        ))
    );
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());

    // a supplied scheme loaded: the PC speaker everywhere it sounds
    r.calls.borrow_mut().file = Some(sound.join("Default PC-Speaker.pxs"));
    r.click(s, sounds::SCHEME_LOAD);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::LOAD_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::LOAD_SAVE_DIALOG_FILTER).to_string()
        ))
    );
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));
    paxon::controls::set_selected(r.root(s), sounds::EVENT, Some(3));
    change(&mut r, sounds::EVENT);
    assert!(ui::checked(r.root(s), sounds::SOUND_NONE));

    // the default wave scheme loaded and saved under a name of its own: the paths relative
    r.calls.borrow_mut().file = Some(sound.join("Default Wave.pxs"));
    r.click(s, sounds::SCHEME_LOAD);
    assert!(ui::checked(r.root(s), sounds::SOUND_NONE));
    paxon::controls::set_selected(r.root(s), sounds::EVENT, Some(6));
    change(&mut r, sounds::EVENT);
    assert!(ui::checked(r.root(s), sounds::SOUND_WAVE));
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());
    r.calls.borrow_mut().save = Some(sound.join("Meins"));
    r.click(s, sounds::SCHEME_SAVE);
    assert_eq!(
        r.calls.borrow().dialogs.last().cloned(),
        Some((
            tr!(S::SAVE_DIALOG_TITLE).to_string(),
            sound.clone(),
            tr!(S::LOAD_SAVE_DIALOG_FILTER).to_string()
        ))
    );
    let saved = std::fs::read_to_string(sound.join("Meins.pxs")).unwrap();
    assert!(
        saved.starts_with(
            "[Paxon Sound Scheme]\n00=0,\n01=1,\"Default\\Paxon Connected (outgoing).wav\"\n"
        ),
        "{saved}"
    );
    assert!(saved.contains("06=1,\"Default\\Paxon Ring.wav\"\n"), "{saved}");
    assert_eq!(saved.lines().count(), 21, "{saved}");

    // OK: the settings take the scheme
    r.close(s, DialogResult::Ok);
    let ring = &r.app.config.sounds["ring"];
    assert_eq!(ring.signal, config::Signal::Wave);
    assert_eq!(ring.wav_file, wav.to_string_lossy());
    assert_eq!(r.app.config.sounds["connected_out"].signal, config::Signal::Wave);
    std::mem::drop(r);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn station_database_sound_schemes() {
    use widgets::lists;
    let fonts = crate::resources::fonts();
    let dir = temp_dir("station-schemes");
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.join("paxon.toml")));
    let sound = dir.join("Sound");
    r.app.shared.db().add("DB0ABC").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    {
        let lv = r.root(s).find_mut(stations_win::CALLSIGNS).unwrap();
        lists::select_row(&mut lv.list, Some(0));
    }
    r.event(s, AppEvent::Control(Event::Change(stations_win::CALLSIGNS.into())));
    // the wave button: one file, filtered
    let wav = sound.join("Default").join("Paxon Ring.wav");
    r.calls.borrow_mut().file = Some(wav.clone());
    r.click(s, sounds::WAVE_BROWSE);
    assert_eq!(
        r.calls.borrow().dialogs.last().unwrap().2,
        i18n::tr!(i18n::sounds::OPEN_DIALOG_FILTER)
    );
    assert_eq!(ui::text(r.root(s), sounds::WAVE_FILE), wav.to_string_lossy());

    // a scheme with two sounds: the station gets them as its own, the others unchecked
    let scheme = sound.join("Zwei.pxs");
    std::fs::write(
        &scheme,
        "[Paxon Sound Scheme]\r\n01=2,\r\n06=1,\"Default\\Paxon Ring.wav\"\r\n",
    )
    .unwrap();
    r.calls.borrow_mut().file = Some(scheme);
    r.click(s, sounds::SCHEME_LOAD);
    paxon::controls::set_selected(r.root(s), sounds::EVENT, Some(1));
    r.event(s, AppEvent::Control(Event::Change(sounds::EVENT.into())));
    assert!(ui::checked(r.root(s), sounds::OWN_SOUND));
    assert!(ui::checked(r.root(s), sounds::SOUND_PC_SPEAKER));

    // saved: only what the station sets
    r.calls.borrow_mut().save = Some(sound.join("Station.pxs"));
    r.click(s, sounds::SCHEME_SAVE);
    let saved = std::fs::read_to_string(sound.join("Station.pxs")).unwrap();
    assert_eq!(saved, "[Paxon Sound Scheme]\n01=2,\n06=1,\"Default\\Paxon Ring.wav\"\n");

    r.click(s, stations_win::CLOSE);
    {
        let db = r.app.shared.db();
        let e = db.get("DB0ABC").unwrap();
        assert_eq!(e.sound(1).map(|x| x.signal), Some(2));
        assert_eq!(
            e.sound(6).map(|x| (x.signal, x.wav_file.clone())),
            Some((3, wav.to_string_lossy().into_owned()))
        );
        assert_eq!(e.sounds.len(), 2);
    }
    std::mem::drop(r);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dropped_files_open_the_send_wizard() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("drop");
    let a = dir.join("a.txt");
    std::fs::write(&a, "a").unwrap();
    let sub = dir.join("sub");
    std::fs::create_dir_all(sub.join(".git")).unwrap();
    std::fs::write(sub.join("b.txt"), "b").unwrap();
    std::fs::write(sub.join(".git").join("c.txt"), "c").unwrap();
    let main = r.main;
    let drop = |r: &mut Rig, files: Vec<PathBuf>, target: &str| {
        r.event(main, AppEvent::DroppedFiles { files, target: Some(target.into()) });
    };
    // not connected: nothing happens
    drop(&mut r, vec![a.clone()], &button_name(2));
    assert!(r.h.find(send::FORM).is_none());
    // on the button of a connected channel: it becomes current, its wizard sends the files
    r.connect(2, "DB0XYZ");
    drop(&mut r, vec![a.clone(), sub.clone()], &button_name(2));
    assert_eq!(r.app.model.active, 2);
    let w = r.form(send::FORM);
    let s = |p: &Path| p.to_string_lossy().to_string();
    assert_eq!(ui::list_items(r.root(w), send::FILES), vec![s(&a), s(&sub.join("b.txt"))]);
    assert!(!ui::enabled(r.root(w), send::SEND_TEXT));
    assert!(ui::enabled(r.root(w), send::DONE));
    // the file page is skipped
    r.click(w, send::NEXT);
    assert_eq!(r.root(w).find(send::PAGES).unwrap().active_page_name(), send::OPTIONS_PAGE);
    // on the console: added to the open wizard, each file once
    drop(&mut r, vec![a.clone(), sub.join(".git").join("c.txt")], &console_name(2));
    assert_eq!(r.h.names().iter().filter(|n| *n == send::FORM).count(), 1);
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), 3);
    // elsewhere: not taken
    drop(&mut r, vec![dir.join("x")], main_win::STATUS_BAR);
    assert_eq!(ui::list_items(r.root(w), send::FILES).len(), 3);
    let _ = std::fs::remove_dir_all(dir);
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

#[test]
fn console_text_is_kept_across_restarts() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(dir.path().join("paxon.toml")));
    let main = r.main;
    for no in [0, 2] {
        let buf = r.root(main).find_mut(&console_name(no)).unwrap().console.as_mut().unwrap();
        buf.write(&format!("Kanal {no}\r\n"));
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
        let il = r.root(main).find_mut(&input_name(no)).unwrap().input.as_mut().unwrap();
        il.restore(text, sent);
    };
    set_input(&mut r, 2, all, &sent);
    set_input(&mut r, 1, "weg", &[]);
    // after each event, into the mapped files: there without the end of the program (a crash)
    let save = |r: &mut Rig| {
        let app = &mut r.app;
        r.h.event(main, AppEvent::Wake, &mut |cx, _| {
            app.save_text_buffers(cx);
            Flow::Continue
        });
    };
    save(&mut r);
    let buffers = dir.path().join("Text Buffers");
    let file = |no: usize| buffers.join(format!("Buffer{no:02X}.pxm"));
    assert!(file(0).is_file() && file(2).is_file());
    let input_file = |no: usize| buffers.join(format!("Input{no:02X}.txt"));
    assert!(input_file(1).is_file() && input_file(2).is_file() && !input_file(0).exists());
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
    let kept = std::fs::read_to_string(input_file(2)).unwrap();
    assert!(kept.ends_with("\nvorgeschrieben"), "{kept:?}");
    let buf = r.root(main).find_mut(&console_name(2)).unwrap().console.as_mut().unwrap();
    buf.write("weiter\r\n");
    save(&mut r);
    let bytes = std::fs::read(file(2)).unwrap();
    let mut copy = widgets::console::Buffer::new(80, 10);
    assert!(super::textbuffers::read_pxm(&bytes, &mut copy));
    let lines: Vec<String> = (0..copy.rows).map(|y| copy.line(y)).collect();
    assert!(lines.ends_with(&["Kanal 2".into(), "weiter".into(), String::new()]), "{lines:?}");
    let form = r.root(main).clone();
    r.app.save_text_buffers_of(&form);
    std::mem::drop(r);

    // the next start: the text is back; the files of a channel no longer there go
    let old = |no: usize| buffers.join(format!("Buffer{no:02X}.pxb"));
    std::fs::write(file(9), b"alt").unwrap();
    std::fs::write(old(9), b"alt").unwrap();
    std::fs::write(input_file(9), b"alt").unwrap();
    let forms = Forms::default();
    let mut config = config::Config::default();
    config.general.channels = 4;
    let mut form = forms.load(main_win::FORM, &fonts).unwrap();
    build_main_window(&mut form, &fonts, &config);
    super::load_text_buffers(&mut form, Some(dir.path()), None, 4);
    let text = |no: usize| {
        let buf = form.find(&console_name(no)).unwrap().console.as_ref().unwrap();
        (0..buf.rows).map(|y| buf.line(y)).collect::<Vec<_>>().join("\n")
    };
    assert!(text(2).contains("Kanal 2"), "{}", text(2));
    assert!(text(0).contains("Kanal 0"));
    assert!(!text(1).contains("Kanal"));
    assert!(!file(9).exists() && !old(9).exists() && !input_file(9).exists());
    // the input lines with the text written ahead only, without what was sent before and
    // after it, the caret in the empty line after it
    let input = |no: usize| form.find(&input_name(no)).unwrap().input.as_ref().unwrap();
    let shown = format!("{ahead}\n");
    assert_eq!(input(2).text(), shown);
    assert_eq!(input(2).sent(), marks(&shown, &[]));
    let end = shown.chars().count();
    assert_eq!(input(2).state.selection(), (end, end));
    assert_eq!(input(1).text(), "");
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
    assert_eq!(r.app.dialogs.find_mut::<ConnectDialog>().map(|(_, d)| d.channel), Some(1));
    assert!(!enabled(&mut r, d, connect::OK));
    r.close(d, DialogResult::Cancel);
    assert!(r.app.dialogs.find_mut::<ConnectDialog>().is_none());

    // a port the core does not know: the connect fails with a message on the dialog
    r.app.model.ports.states.insert(
        99,
        super::PortState {
            status: paxcore::DeviceStatus::Ready,
            text: String::new(),
            info: Some(paxcore::PortInfo {
                name: "Testport".into(),
                id: "TEST99".into(),
                ready_text: String::new(),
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
    let lv = r.root(d).find_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(&mut lv.list, None);
    r.click(d, connect::OK);
    let msg = r.form(msg_box::FORM);
    assert!(
        r.root(msg).find(msg_box::MESSAGE).map(|l| l.caption()).unwrap_or("").contains("Kanal"),
        "{:?}",
        r.h.names()
    );
    r.close(msg, DialogResult::Ok);
    let lv = r.root(d).find_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(&mut lv.list, Some(0));
    r.click(d, connect::OK);
    assert!(!enabled(&mut r, d, connect::CANCEL));
    let sent = r.core.take_sent();
    let connect = sent.iter().find_map(|c| match c {
        Command::Connect { channel, port, my_call, path, .. } => {
            Some((*channel, *port, my_call.as_str(), path.as_str()))
        }
        _ => None,
    });
    assert_eq!(connect, Some((Some(1), 99, "DG1FAZ", "DB0TST")));
    // the core knows no port 99
    r.core(CoreEvent::ConnectResult { channel: 1, result: Err(paxcore::ConnectError::NoDevice) });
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
        99,
        super::PortState {
            status: paxcore::DeviceStatus::Ready,
            text: String::new(),
            info: Some(paxcore::PortInfo {
                name: "Testport".into(),
                id: "TEST99".into(),
                ready_text: String::new(),
            }),
        },
    );
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    let lv = r.root(d).find_mut(connect::PORTS).unwrap();
    widgets::lists::select_row(&mut lv.list, None);
    // F1 picks the only port, F2 has none: a beep
    assert_eq!(r.event(d, AppEvent::KeyDown(Key::F(1), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 0);
    let lv = &r.root(d).find(connect::PORTS).unwrap().list;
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
}

#[test]
fn connect_dialog_keeps_the_ports_it_shows() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let port = |name: &str, id: &str| super::PortState {
        status: paxcore::DeviceStatus::Ready,
        text: String::new(),
        info: Some(paxcore::PortInfo {
            name: name.into(),
            id: id.into(),
            ready_text: String::new(),
        }),
    };
    r.app.model.ports.states.insert(99, port("Testport", "TEST99"));
    // for the monitor: the port chosen becomes the port of the UI frames
    r.app.model.active = 0;
    let main = r.main;
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    ui::set_text(r.root(d), connect::MY_CALL, "DG1FAZ");
    ui::set_text(r.root(d), connect::CALL, "CQ");
    r.event(d, AppEvent::Control(Event::Change(connect::CALL.into())));
    // a device gets ready while the dialog is open: its port would come before the one shown
    r.app.model.ports.states.insert(5, port("Neu", "NEW5"));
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
    r.app.model.ports.devices = vec![7, 8];
    for (no, name) in [(7, "AXUDP oe2xal.oe2wao.info:10093"), (8, "AXUDP stwo.biz:10090")] {
        let info = paxcore::PortInfo {
            name: name.into(),
            id: format!("AXUDP{no}"),
            ready_text: String::new(),
        };
        let state = super::PortState {
            status: paxcore::DeviceStatus::Ready,
            text: String::new(),
            info: Some(info),
        };
        r.app.model.ports.states.insert(no, state);
    }
    let main = r.main;
    r.click(main, main_win::CONNECT);
    let d = r.form(connect::FORM);
    let rows = &r.root(d).find(connect::PORTS).unwrap().list.rows;
    let names: Vec<&str> = rows.iter().map(|row| row.cells[0].as_str()).collect();
    assert_eq!(names, ["AXUDP OE2XAL", "AXUDP stwo.biz:10090"]);
}

#[test]
fn settings_that_cannot_be_written_are_reported_once() {
    let fonts = crate::resources::fonts();
    let dir = tempfile::tempdir().unwrap();
    // a folder where the settings file should be
    let path = dir.path().join("paxon.toml");
    std::fs::create_dir(&path).unwrap();
    let mut r = Rig::with(&fonts, config::Config::default(), Some(path));
    let main = r.main;
    r.app.persist();
    r.event(main, AppEvent::Wake);
    let msg = r.form(msg_box::FORM);
    let text = r.root(msg).find(msg_box::MESSAGE).map(|l| l.caption().to_string());
    assert!(text.is_some_and(|t| t.contains("Einstellungen") && t.contains("paxon.toml")));
    r.close(msg, DialogResult::Ok);
    // the next change fails as well: no second message
    r.app.config.general.channels = 5;
    r.app.persist();
    r.event(main, AppEvent::Wake);
    assert!(r.h.find(msg_box::FORM).is_none(), "{:?}", r.h.names());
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
    assert_eq!(r.app.config.general.channels, 6);
    assert!(r.root(main).find(&console_name(6)).is_some_and(|c| c.console.is_some()));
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
        |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console.as_ref().unwrap().rows;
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
    let i = paxon::settings_form::FONT_PERCENTS.iter().position(|&p| p == 150).unwrap();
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
    use paxon::settings_form::{FONT_PERCENTS, console_font};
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
        channel: 1,
        status: ConnStatus::Connected,
        call: "DB0TST".into(),
        ..ChannelInfo::default()
    };
    let hint = |r: &mut Rig, name: Option<&str>| {
        let root = r.root(main);
        App::update_button(root, &info, name, false);
        root.find_item(&super::button_name(1)).unwrap().hint.clone()
    };
    assert!(hint(&mut r, None).starts_with("DB0TST\rName: Unbekannt\rTyp: "));
    // an entry without a name: empty
    assert!(hint(&mut r, Some("")).starts_with("DB0TST\rName: \rTyp: "));
    assert!(hint(&mut r, Some("Testdigi")).contains("Name: Testdigi"));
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
        let lv = r.root(s).find(dev::DEVICE_LIST).unwrap();
        lv.list.rows.iter().map(|row| row.cells[1].clone()).collect()
    };
    // the device page shown
    let pc = r.root(s).find_mut(settings::PAGES).unwrap();
    let page = pc.children[paxon::settings_form::PAGE_DEVICES].name.clone();
    pc.set_active_page(&page);
    r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    r.root(s).layout(&fonts);
    let lv = r.root(s).find_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(&mut lv.list, Some(0));
    assert!(r.h.set_focus(s, dev::DEVICE_LIST));
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Down, ctrl)), Flow::UsedUp);
    assert!(rows(&mut r)[0].starts_with("COM99"), "{:?}", rows(&mut r));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Up, ctrl)), Flow::UsedUp);
    assert!(rows(&mut r)[0].starts_with("COM98"));
    // without Ctrl the list moves its selection itself
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::Down, Mods::default())), Flow::Continue);
}

/// Weiter and Zurück focus the first control of the page; the mailbox text boxes focus their
/// memos, which (like the list of parts) have the button face's colour while off; F11 goes to
/// the main window.
#[test]
fn send_wizard_focus_colours_and_f11() {
    use widgets::color;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let dir = temp_dir("send-focus");
    let a = dir.join("a.bin");
    std::fs::write(&a, b"1").unwrap();
    r.calls.borrow_mut().files = vec![a.clone()];
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    let focused = |r: &mut Rig, n: &str| r.root(w).find(n).unwrap().ui.focused;
    let colour = |r: &mut Rig, n: &str| r.root(w).find(n).unwrap().color;
    r.click(w, send::NEXT);
    let first = paxon::dialogs::first_tab_stop(r.root(w), send::FILES_PAGE).unwrap();
    assert!(focused(&mut r, &first), "{first}");
    r.click(w, send::ADD_FILE);
    r.click(w, send::NEXT);
    assert_eq!(colour(&mut r, send::TEXT_AFTER), color::BTN_FACE);
    assert_eq!(colour(&mut r, send::PARTS), color::BTN_FACE);
    ui::set_checked(r.root(w), send::SEND_TEXT_AFTER, true);
    r.click(w, send::SEND_TEXT_AFTER);
    assert!(focused(&mut r, send::TEXT_AFTER));
    assert_eq!(colour(&mut r, send::TEXT_AFTER), color::WINDOW);
    ui::set_checked(r.root(w), send::SPLIT, true);
    r.click(w, send::SPLIT);
    assert_eq!(colour(&mut r, send::PARTS), color::WINDOW);
    r.click(w, send::BACK);
    assert!(focused(&mut r, &first));
    // F11: to the last mailbox list, the main window to the front with its console focused
    r.h.take_fronted();
    assert_eq!(r.event(w, AppEvent::KeyDown(Key::F(11), Mods::default())), Flow::UsedUp);
    let main = r.main;
    let console = console_name(r.app.model.active);
    assert!(r.root(main).find(&console).unwrap().ui.focused);
    assert!(r.h.take_fronted().contains(&main));
    let _ = std::fs::remove_dir_all(dir);
}

/// Entfernen in the templates dialog leaves the focus on the list.
#[test]
fn templates_remove_focuses_the_list() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.menu(main_win::SEND_ITEM);
    let w = r.form(send::FORM);
    r.click(w, &format!("{}{}", send::TEMPLATE_AFTER_PREFIX, send::TEMPLATE_EDIT));
    let t = r.form(templates::FORM);
    assert!(r.h.set_focus(t, templates::TEXT));
    r.click(t, templates::REMOVE);
    assert!(r.root(t).find(templates::TEMPLATES).unwrap().ui.focused);
}

/// A settings page shown for the first time focuses its first control; the buttons of the
/// device page leave the focus on the device list.
#[test]
fn settings_pages_and_device_buttons_focus() {
    let fonts = crate::resources::fonts();
    let mut config = config::Config::default();
    let tnc = config::TncSettings { port: "COM98".into(), ..Default::default() };
    config.devices = vec![config::Device::new(config::DeviceKind::Kiss(tnc))];
    let mut r = Rig::with(&fonts, config, None);
    let main = r.main;
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    let page_name =
        |r: &mut Rig, i: usize| r.root(s).find(settings::PAGES).unwrap().children[i].name.clone();
    let show = |r: &mut Rig, page: &str| {
        r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(page);
        r.event(s, AppEvent::Control(Event::Change(settings::PAGES.into())));
    };
    let devices = page_name(&mut r, paxon::settings_form::PAGE_DEVICES);
    show(&mut r, &devices);
    let first = paxon::dialogs::first_tab_stop(r.root(s), &devices).unwrap();
    assert!(r.root(s).find(&first).unwrap().ui.focused, "{first}");
    // the general page was shown at the start: the focus stays where it is
    let general = page_name(&mut r, 0);
    show(&mut r, &general);
    let first_general = paxon::dialogs::first_tab_stop(r.root(s), &general).unwrap();
    assert!(!r.root(s).find(&first_general).unwrap().ui.focused);
    show(&mut r, &devices);
    let lv = r.root(s).find_mut(dev::DEVICE_LIST).unwrap();
    widgets::lists::select_row(&mut lv.list, Some(0));
    assert!(r.h.set_focus(s, dev::ADD));
    r.click(s, dev::DOWN);
    assert!(r.root(s).find(dev::DEVICE_LIST).unwrap().ui.focused);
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

/// Another language takes effect at once: the main window's menus and status bar and the
/// open settings dialog show it, and what the user did in the dialog stays.
#[test]
fn another_language_at_once() {
    use i18n::Language::{English, French, German};
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let main = r.main;
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    r.click(main, main_win::SETTINGS);
    let s = r.form(settings::FORM);
    // the user's changes: a page, a typed value, a choice, the window's place
    r.root(s).find_mut(settings::PAGES).unwrap().set_active_page(settings::TEXTS_PAGE);
    let folder = temp_dir("language").to_string_lossy().into_owned();
    ui::set_text(r.root(s), files::RECEIVE_FOLDER, &folder);
    r.root(s).find_mut(general::INCOMING).unwrap().set_selected(Some(2));
    let placed = widgets::widget::Placement::Saved { x: 40, y: 50, scale: None };
    r.root(s).window_mut().unwrap().placement = placed;
    let greeting = ui::text(r.root(s), texts::TEXT);
    assert_eq!(i18n::language(), German);
    for (row, lang) in [(1, English), (2, French), (0, German), (1, English)] {
        r.menu(main_win::LANGUAGE_ITEM);
        let l = r.form(languages::FORM);
        let list = &mut r.root(l).find_mut(languages::LANGUAGE_LIST).unwrap().list;
        widgets::lists::select_row(list, Some(row));
        r.close(l, DialogResult::Ok);
        let open = [main_win::FORM, dev_status::FORM, settings::FORM];
        assert_eq!(r.h.names(), open, "no restart dialog");
        assert_eq!(i18n::language(), lang);
        // the main window
        let item = |r: &mut Rig, name: &str| r.root(main).find_item(name).unwrap().caption.clone();
        assert_eq!(item(&mut r, main_win::FILE_MENU), i18n::form::main::FILE_MENU.text_in(lang));
        assert_eq!(item(&mut r, main_win::LANGUAGE_ITEM), i18n::form::main::LANGUAGE.text_in(lang));
        assert_eq!(r.panel(0), paxcore::ConnStatus::Disconnected.text());
        // a window beside it
        assert_eq!(r.root(ds).caption(), i18n::form::device_status::TITLE.text_in(lang));
        // the dialog: the form's texts and those the program filled in
        assert_eq!(r.root(s).caption(), i18n::form::settings::TITLE.text_in(lang));
        let label = r.root(s).find(general::CHANNELS_LABEL).unwrap().caption().to_string();
        assert_eq!(label, i18n::form::general::CHANNELS_LABEL.text_in(lang));
        let incoming = ui::list_items(r.root(s), general::INCOMING);
        assert_eq!(incoming[2], i18n::my_calls::INCOMING_CONNECT_BUSY.text_in(lang));
        let kinds = ui::list_items(r.root(s), texts::TEXT_KIND);
        assert_eq!(kinds, paxon::settings_form::text_kind_names());
        // what the user did
        let root = r.root(s);
        assert_eq!(root.find(settings::PAGES).unwrap().active_page_name(), settings::TEXTS_PAGE);
        assert_eq!(ui::text(root, files::RECEIVE_FOLDER), folder);
        assert_eq!(root.find(general::INCOMING).unwrap().selected(), Some(2));
        assert_eq!(root.window().unwrap().placement, placed);
        // the program's greeting shown when the dialog opened stays the program's (CF-2)
        assert_eq!(ui::text(root, texts::TEXT), greeting);
    }
    // forms opened now come in the language
    r.menu(main_win::DEVICE_STATUS_ITEM);
    assert!(r.h.find(dev_status::FORM).is_none());
    r.menu(main_win::DEVICE_STATUS_ITEM);
    let ds = r.form(dev_status::FORM);
    assert_eq!(r.root(ds).caption(), i18n::form::device_status::TITLE.text_in(English));
    // OK keeps the greeting the program's: it follows the language
    r.press(s, settings::OK);
    assert_eq!(r.app.config.texts.greeting, None);
    assert_eq!(r.app.config.files.receive, folder);
}

/// The station database: "Firewall" shows the global setting when unchecked and the
/// station's own again when checked; F2 in the list and a failed removal beep.
#[test]
fn station_database_firewall_and_beeps() {
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.config.general.incoming_connects = config::IncomingConnect::Busy;
    r.app.shared.db().add("DB0FW").unwrap();
    r.menu(main_win::STATIONS_ITEM);
    let s = r.form(stations_win::FORM);
    let combo = |r: &mut Rig| r.root(s).find(stations_win::INCOMING).unwrap().selected();
    // no own setting: the global one (Busy)
    assert_eq!(combo(&mut r), Some(2));
    ui::set_checked(r.root(s), stations_win::FIREWALL, true);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(2));
    r.root(s).find_mut(stations_win::INCOMING).unwrap().set_selected(Some(1));
    ui::set_checked(r.root(s), stations_win::FIREWALL, false);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(2));
    // checked again: the choice made before
    ui::set_checked(r.root(s), stations_win::FIREWALL, true);
    r.click(s, stations_win::FIREWALL);
    assert_eq!(combo(&mut r), Some(1));
    // F2 in the list: no renaming, a beep
    assert!(r.h.set_focus(s, stations_win::CALLSIGNS));
    let lv = r.root(s).find_mut(stations_win::CALLSIGNS).unwrap();
    widgets::lists::select_row(&mut lv.list, Some(0));
    assert_eq!(r.event(s, AppEvent::KeyDown(Key::F(2), Mods::default())), Flow::UsedUp);
    assert_eq!(r.calls.borrow().beeps, 1);
    // removed meanwhile elsewhere: the removal fails with a beep
    r.click(s, stations_win::REMOVE_CALLSIGN);
    let msg = r.form(msg_box::FORM);
    assert!(r.app.shared.db().delete("DB0FW"));
    r.close(msg, DialogResult::Yes);
    assert_eq!(r.calls.borrow().beeps, 2);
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
    let info = |channel: usize, status: ConnStatus| {
        CoreEvent::Channel(ChannelInfo {
            channel,
            status,
            call: "DL1ABC".into(),
            my_call: "TEST1".into(),
            ..ChannelInfo::default()
        })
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

/// The hint over a callsign in a console looks the station up in the database of the program
/// of this thread, not in that of the first program started in the process.
#[test]
fn console_text_hint_uses_the_database_of_its_program() {
    let fonts = crate::resources::fonts();
    let first = Rig::new(&fonts);
    first.app.shared.db().add("DB0ONE").unwrap().name = "One".into();
    assert_eq!(super::actions::text_hint("db0one").as_deref(), Some("DB0ONE\rOne"));
    let second = Rig::new(&fonts);
    second.app.shared.db().add("DB0TWO").unwrap().name = "Two".into();
    assert_eq!(super::actions::text_hint("DB0TWO-3").as_deref(), Some("DB0TWO\rTwo"));
    assert_eq!(super::actions::text_hint("DB0ONE"), None);
    drop(first);
}

/// A dialog taken out of the register for a call is back in its place after the call, also
/// when the call panics (the event loop catches the panic and the program goes on, PX-7).
#[test]
fn a_dialog_taken_out_comes_back_after_a_panic() {
    struct Probe(String);
    impl super::dialogs::Dialog for Probe {}
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    let f = r.forms.load(paxon::forms::info::id::FORM, &fonts).unwrap();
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
    use paxon::forms::find::id as find;
    let fonts = crate::resources::fonts();
    let mut r = Rig::new(&fonts);
    r.app.model.active = 1;
    r.write_console("Hallo DB0XYZ\r\nnichts\r\nDB0XYZ hier\r\n");
    r.menu(main_win::FIND_ITEM);
    let f = r.form(find::FORM);
    assert!(!r.h.is_modal(f));
    let main = r.main;
    let buf = |r: &mut Rig| r.root(main).find(&console_name(1)).unwrap().console.clone().unwrap();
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

/// View › Link inspector: the path and the counters of the active channel's link, a sample
/// a second in the charts; another channel starts anew.
#[test]
fn link_inspector_shows_the_link_of_the_active_channel() {
    use paxcore::{L2Stats, LinkStats, LinkStatus};
    use paxon::forms::link_inspector::id as li;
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
    r.core(CoreEvent::LinkStats { channel: 1, stats: Some(stats) });
    r.core(CoreEvent::LinkStats { channel: 1, stats: Some(LinkStats { rx_bytes: 3000, ..stats }) });
    assert_eq!(caption(r.root(w), li::PATH), "TEST1 > DB0XYZ");
    assert_eq!(caption(r.root(w), li::STATE), "Kanal 1");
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
    r.core(CoreEvent::LinkStats { channel: 2, stats: Some(stats) });
    assert_eq!(series(&mut r, li::FRAMES)[0].len(), 2);
    // another channel: anew, without a link there, its figures asked for at once (not a
    // second after the last ones)
    r.app.model.active = 2;
    let main = r.main;
    let switched = std::time::Instant::now();
    r.event(main, AppEvent::Wake);
    assert!(r.app.ui.inspector.as_ref().unwrap().asked.is_some_and(|t| t >= switched));
    assert_eq!(caption(r.root(w), li::PATH), "Keine Verbindung im aktiven Kanal");
    assert!(series(&mut r, li::FRAMES)[0].is_empty());
    r.menu(main_win::LINK_INSPECTOR_ITEM);
    assert!(r.h.find(li::FORM).is_none());
    assert_eq!(r.action(main_win::LINK_INSPECTOR, "Checked"), Some(false));
}

/// The caption of control `name` of `root`.
fn caption(root: &mut Control, name: &str) -> String {
    root.find(name).map(|c| c.caption().to_string()).unwrap_or_default()
}
