//! The program with its main window for the tests, the system faked: the actions driven
//! on the built-in forms, without windows, each item clicked and the dialogs answered as
//! the user would.

pub(super) use std::cell::RefCell;
pub(super) use std::path::{Path, PathBuf};
pub(super) use std::rc::Rc;

pub(super) use paxcore::testing::{CH1, ch};
pub(super) use paxcore::{
    ChannelInfo, ChannelNo, Command, ConnStatus, Console, Event as CoreEvent, PortId,
    TransferProgress,
};
pub(super) use widgets::input::{Event, Key, Mods};
pub(super) use widgets::widget::{DialogResult, Kind, ScrollBars, Shortcut};
pub(super) use widgets::window::{AppEvent, Flow, FormId, Harness};
pub(super) use widgets::{Control, Fonts};

pub(super) use super::connect_dlg::ConnectDialog;
pub(super) use super::fake_core::FakeCore;
pub(super) use super::ui::{self, Host};
pub(super) use super::{App, build_main_window, button_name, console_name, input_name};
pub(super) use crate::Forms;
pub(super) use crate::forms::connect::id as connect;
pub(super) use crate::forms::devices::id as dev;
pub(super) use crate::forms::display::id as display;
pub(super) use crate::forms::files::id as files;
pub(super) use crate::forms::general::id as general;
pub(super) use crate::forms::info::id as info;
pub(super) use crate::forms::languages::id as languages;
pub(super) use crate::forms::link_inspector::id as link_inspector;
pub(super) use crate::forms::main::id as main_win;
pub(super) use crate::forms::message_box::id as msg_box;
pub(super) use crate::forms::overwrite_append::id as overwrite;
pub(super) use crate::forms::remote_commands::id as remote_cmds;
pub(super) use crate::forms::send_file::id as send;
pub(super) use crate::forms::send_file_parts::id as parts;
pub(super) use crate::forms::send_file_templates::id as templates;
pub(super) use crate::forms::settings::id as settings;
pub(super) use crate::forms::sounds::id as sounds;
pub(super) use crate::forms::station_edit::id as station_edit;
pub(super) use crate::forms::station_password::id as station_pw;
pub(super) use crate::forms::stations::id as stations_win;
pub(super) use crate::forms::text_settings::id as text_set;
pub(super) use crate::forms::texts::id as texts;

/// What the actions asked of the system.
#[derive(Default)]
pub(super) struct Calls {
    /// Files the open dialog returns.
    pub(super) files: Vec<PathBuf>,
    /// The file the save dialog returns.
    pub(super) save: Option<PathBuf>,
    pub(super) urls: Vec<String>,
    pub(super) save_names: Vec<String>,
    pub(super) beeps: usize,
    /// The notifications shown and not cleared.
    pub(super) notes: Vec<services::notify::Note>,
    pub(super) note_clicked: Option<services::notify::Clicked>,
    /// The file the dialog for one file returns.
    pub(super) file: Option<PathBuf>,
    /// The folder the folder dialog returns.
    pub(super) folder: Option<PathBuf>,
    /// The single-file, folder and save dialogs shown: title, start folder, filter.
    pub(super) dialogs: Vec<(String, PathBuf, String)>,
    /// The core the core switcher connects to; none: it is not reached.
    pub(super) next_core: Option<super::fake_core::FakeCore>,
    /// Why a core on another computer tried is not reached; none: it answers as
    /// `tried_computer`.
    pub(super) try_fails: Option<crate::link::ConnectError>,
    pub(super) tried_computer: String,
    /// The cores tried.
    pub(super) tried: Vec<crate::link::CoreChoice>,
    /// The text on the clipboard.
    pub(super) clipboard: Option<String>,
    /// The picture on it.
    pub(super) clipboard_image: Option<(usize, usize, Vec<u8>)>,
}

pub(super) struct Fake(Rc<RefCell<Calls>>);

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

    fn beep(&mut self) {
        self.0.borrow_mut().beeps += 1;
    }

    fn show_note(&mut self, note: services::notify::Note, clicked: services::notify::Clicked) {
        let mut c = self.0.borrow_mut();
        c.notes.push(note);
        c.note_clicked = Some(clicked);
    }

    fn clear_notes(&mut self) {
        self.0.borrow_mut().notes.clear();
    }

    fn core_connector(
        &mut self,
        _choice: &crate::link::CoreChoice,
        _settings: &Path,
        _wake: paxcore::Waker,
    ) -> super::core_switch::Connector {
        let next = self.0.borrow().next_core.clone();
        Box::new(move |done| {
            done(match next {
                Some(core) => Ok(Box::new(core) as Box<dyn paxcore::CoreLink + Send>),
                None => Err("pi:7040: refused".to_string().into()),
            })
        })
    }

    fn core_tryer(&mut self, choice: &crate::link::CoreChoice) -> super::core_dlg::Tryer {
        let mut c = self.0.borrow_mut();
        c.tried.push(choice.clone());
        let tried = match c.try_fails.clone() {
            Some(e) => Err(e),
            None => Ok(crate::link::Tried {
                computer: c.tried_computer.clone(),
                program: "4.0.4040".into(),
            }),
        };
        Box::new(move |done| done(tried))
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.0.borrow().clipboard.clone()
    }

    fn clipboard_image(&mut self) -> Option<(usize, usize, Vec<u8>)> {
        self.0.borrow().clipboard_image.clone()
    }
}

/// The program with its main window as `run_program` makes them, the system faked.
pub(super) struct Rig<'f> {
    pub(super) forms: Forms,
    pub(super) h: Harness<'f>,
    pub(super) app: App,
    pub(super) main: FormId,
    pub(super) calls: Rc<RefCell<Calls>>,
    /// The core the program runs on: what it was sent, the events for it.
    pub(super) core: FakeCore,
}

impl<'f> Rig<'f> {
    pub(super) fn new(fonts: &'f Fonts) -> Rig<'f> {
        Rig::with(fonts, config::Config::default(), None)
    }

    /// With these settings, from the settings file `path` (its folder holds the data).
    pub(super) fn with(
        fonts: &'f Fonts,
        mut config: config::Config,
        path: Option<PathBuf>,
    ) -> Rig<'f> {
        config.general.channels = 4;
        Rig::on_core(fonts, &config.clone(), config, path)
    }

    /// The main window built with the settings `here` of this computer, before the core is
    /// reached, the program started with `config`, which has the core's.
    pub(super) fn on_core(
        fonts: &'f Fonts,
        here: &config::Config,
        config: config::Config,
        path: Option<PathBuf>,
    ) -> Rig<'f> {
        // a test that chooses another language changes only its own thread's
        i18n::isolate_thread();
        let mut form = Forms::default().load(main_win::FORM, fonts).unwrap();
        build_main_window(&mut form, fonts, here);
        Rig::on_window(fonts, form, config, path)
    }

    /// The program started with `config` on the main window `form`, built by the caller.
    pub(super) fn on_window(
        fonts: &'f Fonts,
        form: Control,
        config: config::Config,
        path: Option<PathBuf>,
    ) -> Rig<'f> {
        let forms = Forms::default();
        let mut app = App::start(config, path, || {});
        let core = super::fake_core::last();
        let calls = Rc::new(RefCell::new(Calls::default()));
        app.ui.host = Box::new(Fake(calls.clone()));
        let mut h = Harness::new(fonts);
        let main = h.open(form);
        Rig { forms, h, app, main, calls, core }
    }

    pub(super) fn event(&mut self, id: FormId, e: AppEvent) -> Flow {
        let (app, forms) = (&mut self.app, &self.forms);
        self.h.event(id, e, &mut |cx, e| app.on_event(forms, cx, e))
    }

    pub(super) fn click(&mut self, id: FormId, name: &str) -> Flow {
        self.event(id, AppEvent::Control(Event::Click(name.into())))
    }

    /// Presses the button `name` as the mouse or the keyboard does: its click, then the close
    /// with the button's dialog result if it has one (`widgets::interact`).
    pub(super) fn press(&mut self, id: FormId, name: &str) {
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
    pub(super) fn menu(&mut self, item: &str) {
        let main = self.main;
        self.click(main, item);
    }

    pub(super) fn close(&mut self, id: FormId, result: DialogResult) {
        self.event(id, AppEvent::Control(Event::Close(result)));
    }

    pub(super) fn form(&self, name: &str) -> FormId {
        self.h.find(name).unwrap_or_else(|| panic!("{name} not open: {:?}", self.h.names()))
    }

    pub(super) fn root(&mut self, id: FormId) -> &mut Control {
        self.h.get(id).unwrap()
    }

    /// An event of the core: put into its queue, taken by the program at the `Wake` that
    /// follows, as the core thread would wake it.
    pub(super) fn core(&mut self, e: CoreEvent) {
        self.core.push(e);
        let main = self.main;
        self.event(main, AppEvent::Wake);
    }

    pub(super) fn connect(&mut self, channel: usize, call: &str) {
        self.core(CoreEvent::Channel {
            info: ChannelInfo {
                channel: ChannelNo::new(channel).expect("a channel"),
                status: ConnStatus::Connected,
                call: call.into(),
                my_call: "TEST1".into(),
                local_echo: true,
                ..ChannelInfo::default()
            },
        });
    }

    pub(super) fn panel(&mut self, i: usize) -> String {
        let main = self.main;
        match &self.root(main).find(main_win::STATUS_BAR).unwrap().kind {
            Kind::StatusBar(panes) => panes[i].caption.clone(),
            _ => String::new(),
        }
    }

    pub(super) fn action(&mut self, action: &str, prop: &str) -> Option<bool> {
        let main = self.main;
        let item = self.root(main).item_of_action(action)?;
        match prop {
            "Checked" => Some(item.checked),
            "Enabled" => Some(item.enabled),
            _ => panic!("{prop}"),
        }
    }

    pub(super) fn write_console(&mut self, text: &str) {
        let main = self.main;
        let c = self.root(main).find_mut(&console_name(1)).unwrap();
        c.console_mut().unwrap().write(text);
    }
}

pub(super) fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("paxon-actions-{}-{name}", std::process::id()));
    let _ = portable::fs::remove_dir_all(&d);
    portable::fs::create_dir_all(&d).unwrap();
    d
}

/// The caption of control `name` of `root`.
pub(super) fn caption(root: &mut Control, name: &str) -> String {
    root.find(name).map(|c| c.caption().to_string()).unwrap_or_default()
}
