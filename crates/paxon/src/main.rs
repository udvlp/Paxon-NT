//! Paxon. Without arguments the program itself: the main window wired to the core, the
//! devices of the settings as ports. The other modes render or run single forms, compare them
//! with the reference images, or test the AXUDP path.
//!
//! ```text
//! paxon [--config <paxon.toml>] [--lang EN|FR] [--import-registry | --import-reg <file.reg>]
//! paxon --selftest-axudp
//! paxon --render <form> [--page <n>] [--lang EN|FR] [--out <file.png>] [--show]
//! paxon --run <form> [--page <n>] [--lang EN|FR]
//! paxon --render-all <dir> [--lang EN|FR]
//! paxon --check <reference dir> [--diffs <dir>] [--scale 2]
//! paxon --version
//! ```
//!
//! `<form>` is a module of `paxon::forms`, e.g. `settings` or `send_file`.

// a GUI program without a console window of its own (instance::attach_console)
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod compare;
mod crash;
mod instance;
mod resources;
mod session;
use paxon::version;

use i18n::Language;
use paxon::forms::command::id as command;
use paxon::forms::connect::id as connect;
use paxon::forms::devices::id as dev;
use paxon::forms::display::id as display;
use paxon::forms::extended::id as extended;
use paxon::forms::files::id as files;
use paxon::forms::general::id as general;
use paxon::forms::info::id as info;
use paxon::forms::main::id as main_win;
use paxon::forms::monitor::id as monitor;
use paxon::forms::remote_settings::id as remote_set;
use paxon::forms::settings::id as settings;
use paxon::forms::sound_settings::id as sound_set;
use paxon::forms::text_settings::id as text_set;
use paxon::forms::unhandled_exception::id as error_dlg;
use std::path::{Path, PathBuf};
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};
use widgets::{Control, Fonts};

/// The pages of the settings dialog, in the order of its tabs' numbers.
const SETTINGS_PAGES: [&str; 9] = [
    general::FORM,
    dev::FORM,
    files::FORM,
    display::FORM,
    monitor::FORM,
    text_set::FORM,
    remote_set::FORM,
    sound_set::FORM,
    extended::FORM,
];

/// The tab of each page in `SETTINGS_PAGES`.
const SETTINGS_TABS: [&str; 9] = [
    settings::GENERAL_PAGE,
    settings::DEVICES_PAGE,
    settings::FILES_PAGE,
    settings::DISPLAY_PAGE,
    settings::MONITOR_PAGE,
    settings::TEXTS_PAGE,
    settings::REMOTE_PAGE,
    settings::SOUNDS_PAGE,
    settings::EXTENDED_PAGE,
];

/// The forms in the language of the program.
#[derive(Clone, Copy, Debug, Default)]
struct Forms {
    lang: Language,
}

impl Forms {
    /// The names of all forms.
    fn names(&self) -> impl Iterator<Item = &'static str> {
        paxon::forms::ALL.iter().map(|(n, _)| *n)
    }

    /// The form `name` (a module of `paxon::forms`), laid out.
    fn load(&self, name: &str, fonts: &Fonts) -> Result<Control, Box<dyn std::error::Error>> {
        let build = paxon::forms::by_name(name).ok_or_else(|| format!("no form {name}"))?;
        resources::register_glyphs();
        Ok(build(self.lang, fonts))
    }

    /// A form as it appears when opened: the settings dialog with page `page` filled in, the
    /// main window with sample content.
    fn form(
        &self,
        name: &str,
        page: Option<usize>,
        fonts: &Fonts,
    ) -> Result<Control, Box<dyn std::error::Error>> {
        // the main window as the reference shows it: as designed, before the gutter colours
        // and the stored panel heights of the start (see run_program)
        let mut form = self.load(name, fonts)?;
        if name.eq_ignore_ascii_case(main_win::FORM) {
            fill_main_window(&mut form, fonts);
        }
        if let (true, Some(page)) = (name.eq_ignore_ascii_case(settings::FORM), page) {
            let page = page.min(SETTINGS_PAGES.len() - 1);
            let sub = self.load(SETTINGS_PAGES[page], fonts)?;
            let tab = SETTINGS_TABS[page];
            form.embed(tab, sub, fonts);
            if let Some(pc) = form.find_mut(settings::PAGES) {
                pc.set_active_page(tab);
            }
        }
        Ok(form)
    }

    /// A form as the running program opens it: the settings dialog with every page filled in
    /// (page i goes onto tab i), page `page` active.
    fn live_form(
        &self,
        name: &str,
        page: Option<usize>,
        fonts: &Fonts,
    ) -> Result<Control, Box<dyn std::error::Error>> {
        if !name.eq_ignore_ascii_case(settings::FORM) {
            return self.form(name, page, fonts);
        }
        let mut form = self.load(name, fonts)?;
        let tabs: Vec<String> = form
            .find(settings::PAGES)
            .map(|pc| pc.children.iter().map(|t| t.name.clone()).collect())
            .unwrap_or_default();
        for (tab, sub) in tabs.iter().zip(SETTINGS_PAGES) {
            let sub = self.load(sub, fonts)?;
            form.embed(tab, sub, fonts);
        }
        if let Some(tab) = tabs.get(page.unwrap_or(0).min(tabs.len().saturating_sub(1)))
            && let Some(pc) = form.find_mut(settings::PAGES)
        {
            pc.set_active_page(tab);
        }
        Ok(form)
    }
}

/// The `Action` of a menu or toolbar item, else the item's own name.
fn action_of(c: &Control, item: &str) -> String {
    c.find_item(item).and_then(|i| i.action.clone()).unwrap_or_else(|| item.to_string())
}

/// The program's reactions for `--run`: the main window's menu and toolbar open the settings,
/// connect, command and info dialogs; the dialogs close on their buttons and keys.
fn on_event(forms: &Forms, cx: &mut Context, event: AppEvent) -> Flow {
    let fonts = cx.fonts();
    let form = cx.root().name.clone();
    let open =
        |cx: &mut Context, unit: &str, modal: bool| match forms.live_form(unit, Some(0), fonts) {
            Ok(dialog) if modal => {
                cx.show_modal(dialog);
            }
            Ok(dialog) => {
                cx.show(dialog);
            }
            Err(e) => eprintln!("{unit}: {e}"),
        };
    let plain = Mods::default();
    match event {
        AppEvent::Wake | AppEvent::Starting | AppEvent::Preparing => Flow::Continue,
        AppEvent::MouseDown(..)
        | AppEvent::MouseUp(..)
        | AppEvent::DroppedFiles { .. }
        | AppEvent::DroppedText { .. }
        | AppEvent::DragOver { .. }
        | AppEvent::DragLeave
        | AppEvent::Activated => Flow::Continue,
        AppEvent::Closed { result, root, .. } => {
            println!("{form}: {} closed, DialogResult {result:?}", root.name);
            // the command dialog makes way for the connect dialog
            if root.name == command::FORM && result == DialogResult::Ok {
                open(cx, connect::FORM, true);
            }
            Flow::Continue
        }
        AppEvent::KeyDown(key, mods) => match (form.as_str(), key) {
            // Escape in the main window: the command dialog
            (main_win::FORM, Key::Escape) if mods == plain => {
                open(cx, command::FORM, true);
                Flow::Handled
            }
            // the info window closes on Escape, Enter and Space
            (info::FORM, Key::Escape | Key::Enter | Key::Space) if mods == plain => {
                Flow::Close(DialogResult::Cancel)
            }
            _ => Flow::Continue,
        },
        AppEvent::Control(event) => {
            println!("{form}: {event:?}");
            let Event::Click(name) = event else { return Flow::Continue };
            let action = action_of(cx.root(), &name);
            match (form.as_str(), action.as_str()) {
                (main_win::FORM, main_win::SETTINGS) => match cx.find(settings::FORM) {
                    Some(_) => println!("settings already open"),
                    None => open(cx, settings::FORM, false),
                },
                (main_win::FORM, main_win::CONNECT) => open(cx, connect::FORM, true),
                (main_win::FORM, main_win::INFO) => open(cx, info::FORM, true),
                (main_win::FORM, main_win::EXIT) => return Flow::Close(DialogResult::None),
                (settings::FORM, settings::OK) => return Flow::Close(DialogResult::Ok),
                (settings::FORM, settings::CANCEL) => return Flow::Close(DialogResult::Cancel),
                (connect::FORM, connect::OK) => return Flow::Close(DialogResult::Ok),
                (command::FORM, command::DISCONNECT) => return Flow::Close(DialogResult::Cancel),
                _ => {}
            }
            Flow::Continue
        }
    }
}

/// Sample lines of the consoles, as the reference screenshots show them
/// (`FillConsole` in `Tools/FormShot/FormShot.dpr` of the Delphi version).
const CONSOLE_LINES: [&str; 6] = [
    "Paxon 3.7 - Packet-Radio-Terminal",
    "*** Connected to DB0XYZ",
    "Willkommen auf DB0XYZ, Digipeater in JN49",
    "Befehle: C, D, H, I, L, M, Q, S, U",
    "DB0XYZ> ",
    "Umlaute: äöüÄÖÜß",
];

/// The main window as Paxon fills it at start: consoles for the
/// monitor and channel 1, the channel buttons.
fn fill_main_window(form: &mut Control, fonts: &Fonts) {
    use widgets::widget::{self, Kind};
    let white = widgets::Rgb::new(255, 255, 255);
    let paxon_font = |c: &mut Control| {
        c.align = widgets::form::Align::Fill;
        c.color = white;
        c.font.name = "Paxon".into();
        c.font.height = -12;
    };
    for (no, panel) in [(0, main_win::MONITOR), (1, main_win::OUTPUT)] {
        let Some(parent) = form.find_mut(panel) else { continue };
        let kind = Kind::Console(widget::Console { cols: 80, rows: 100 });
        let mut console =
            parent.new_child(&main_win::console(no), kind, widgets::Rect::new(0, 0, 10, 10));
        paxon_font(&mut console);
        let mut buf = widgets::console::Buffer::new(80, 100);
        for (i, line) in CONSOLE_LINES.iter().enumerate() {
            buf.text_color = (i % 16) as u8;
            buf.write(&format!("{line}\r\n"));
        }
        console.console = Some(buf);
        parent.children.push(console);
    }
    // The input line (white, no border); for now an empty white area.
    if let Some(parent) = form.find_mut(main_win::INPUT) {
        let mut edit = parent.new_child(
            &main_win::input_line(1),
            Kind::InputLine,
            widgets::Rect::new(0, 0, 10, 10),
        );
        paxon_font(&mut edit);
        edit.font.color = widgets::Rgb::new(0, 0, 0);
        edit.tab_order = Some(0);
        let mut il = widgets::inputline::InputLine::new();
        il.background = edit.color;
        edit.input = Some(il);
        parent.children.push(edit);
    }
    if let Some(bar) = form.bar_mut(main_win::CHANNEL_BAR) {
        for no in 0..=4 {
            let caption = if no == 0 { "Monitor".to_string() } else { no.to_string() };
            bar.items.push(widget::MenuItem {
                name: main_win::channel_button(no),
                caption,
                ..widget::MenuItem::default()
            });
        }
    }
    form.layout(fonts);
}

/// The settings, their file and the station database opened with them.
type Opened = (config::Config, Option<PathBuf>, app::OpenedDatabase);

/// How far the start before the main window has come (`AppEvent::Preparing`).
enum Start {
    /// Not begun: the settings and their file.
    Settings(config::Config, Option<PathBuf>),
    /// The station database is opened and to be checked; its window is being opened.
    Checking(Opened, app::CheckWindow),
    /// The check is done and its window is closing.
    Checked(Opened),
    Done,
}

/// The program: settings loaded (or imported from the registry at the first start), the core
/// started, the main window shown; the settings are saved when it closes.
fn run_program(
    lang: Option<Language>,
    fonts: &Fonts,
    file: Option<PathBuf>,
    import: Option<paxon::setup::Import>,
) -> Result<(), Box<dyn std::error::Error>> {
    // one program per settings file; a second start brings the first to the front
    let settings = file.clone().or_else(config::Config::default_path);
    let Some(_instance) = instance::claim(settings.as_deref()) else {
        instance::activate_running(settings.as_deref());
        std::process::exit(2);
    };
    // a second start asks for the window (instance::listen, other systems than Windows)
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // the App Paths entry (HKEY_CURRENT_USER); not for a start with
    // --config (another settings file: a portable or test start leaves the registry alone)
    if file.is_none()
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = config::Config::register_app_path(&exe);
    }
    let (mut config, path, note) = paxon::setup::load_config(file, import);
    if let Some(n) = note {
        eprintln!("{n}");
    }
    config.state.dirty = true;
    // the version of this start; another one checks the database
    config.state.started(paxon::version::PRODUCT);
    // the first start: the language of the system (German or English); any other is asked
    // for once the main window runs
    if config.general.language.is_empty()
        && let Some(code) = paxon::setup::system_language()
    {
        config.general.language = code.to_string();
    }
    // the language chosen (Extras / Sprache) for forms and messages, unless --lang says
    // otherwise
    let lang = lang.or_else(|| Language::from_code(&config.general.language)).unwrap_or_default();
    i18n::set_language(lang);
    let forms = &Forms { lang };
    // unhandled errors are reported in the error dialog, with its texts
    if let Ok(dlg) = forms.load(error_dlg::FORM, fonts) {
        let caption = dlg.caption();
        let caption = if caption.is_empty() { "Paxon" } else { caption }.to_string();
        let intro = dlg.find(error_dlg::INTRO).map(|l| l.caption().to_string()).unwrap_or_default();
        crash::install(caption, intro);
    }
    // the forms show images from here on
    app::image_list_init(&config);
    let mut form = forms.load(main_win::FORM, fonts)?;
    app::restore_placement(&mut form, &config.windows.main, fonts);
    app::editor_gutter(&mut form, fonts);
    // "Paxon NT 4.0.4003"
    form.set_caption(&instance::window_caption());
    app::build_main_window(&mut form, fonts, &config);
    let data = path.as_deref().and_then(std::path::Path::parent);
    // the console buffers of the earlier Paxon (Delphi) are taken over only for the settings
    // in their usual place
    let legacy = (path.is_some() && path == config::Config::default_path())
        .then(app::legacy_text_buffers)
        .flatten();
    app::load_text_buffers(&mut form, data, legacy.as_deref(), config.general.channels as usize);
    let splash_enabled = config.general.splash_screen;
    let mut start = Start::Settings(config, path);
    let mut splash = app::Splash::Off;
    let mut errors = crash::Reporter::default();
    // the handler owns the program; it comes back here when the loop has ended
    let shared = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = shared.clone();
    let result = widgets::window::run_app_with_waker(form, fonts, move |waker| {
        #[cfg(not(windows))]
        if let Some(s) = &settings {
            let w = waker.clone();
            instance::listen(s, asked.clone(), move || {
                w.wake();
            });
        }
        #[cfg(windows)]
        let _ = &settings;
        let wake: paxcore::Waker = {
            let w = waker.clone();
            std::sync::Arc::new(move || {
                w.wake();
            })
        };
        let w = waker.clone();
        crash::set_waker(move || w.wake());
        session::watch(move || waker.wake());
        move |cx: &mut Context, event: AppEvent| {
            if let Some(flow) = errors.event(cx, &event) {
                return flow;
            }
            let mut slot = slot.borrow_mut();
            let woken = matches!(event, AppEvent::Wake);
            let flow = match (slot.as_mut(), event) {
                // the splash screen first, then the start with its
                // steps shown on it, then the main window
                (None, AppEvent::Starting) => {
                    splash = app::Splash::open(splash_enabled, forms, cx);
                    Flow::Continue
                }
                // the station database first; a check asked for shows its own window and
                // runs in the next Preparing, the rest of the start once that window has gone
                (None, AppEvent::Preparing) => {
                    let finish =
                        |cx: &mut Context, splash: &mut app::Splash, (config, path, db): Opened| {
                            let mut a =
                                app::App::start_with(config, path, db, wake.clone(), &mut |t| {
                                    splash.status(cx, t)
                                });
                            a.started(cx, std::mem::take(splash), wake.clone());
                            a
                        };
                    start = match std::mem::replace(&mut start, Start::Done) {
                        Start::Settings(mut config, path) => {
                            splash.status(cx, i18n::tr!(i18n::main::INIT_STATIONS));
                            let db = app::App::open_database(&mut config, path.as_deref());
                            if db.needs_check() {
                                let window = app::CheckWindow::open(forms, cx);
                                Start::Checking((config, path, db), window)
                            } else {
                                *slot = Some(finish(cx, &mut splash, (config, path, db)));
                                Start::Done
                            }
                        }
                        Start::Checking((config, path, mut db), window) => {
                            window.run(cx, &mut db);
                            Start::Checked((config, path, db))
                        }
                        Start::Checked(opened) => {
                            *slot = Some(finish(cx, &mut splash, opened));
                            Start::Done
                        }
                        Start::Done => Start::Done,
                    };
                    Flow::Continue
                }
                (None, _) => Flow::Continue,
                // the session ends: the program ends as if its window were closed
                (Some(_), AppEvent::Wake) if session::take_asked() => {
                    Flow::Close(DialogResult::Cancel)
                }
                (Some(app), event) => {
                    if woken && asked.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        let main = cx.form();
                        cx.restore(main);
                    }
                    let handled = crash::guard(|| {
                        let flow = app.on_event(forms, cx, event);
                        // what the event changed is written at once (a crash loses nothing)
                        app.persist();
                        app.save_text_buffers(cx);
                        flow
                    });
                    match handled {
                        Ok(flow) => flow,
                        Err(text) => {
                            errors.report(forms, cx, &text);
                            Flow::Continue
                        }
                    }
                }
            };
            if woken {
                errors.report_pending(forms, cx);
            }
            flow
        }
    });
    let main = result.as_ref().ok().map(|(_, root)| root);
    if let Some(app) = shared.borrow_mut().take() {
        app.finish(main);
    }
    session::done();
    result?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    instance::attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value =
        |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--version") {
        println!("Paxon {} (Build {})\n{}", version::VERSION, version::BUILD, version::COPYRIGHT);
        return Ok(());
    }
    // the texts in the language of --lang (the program's own setting comes in run_program)
    let lang = match value("--lang") {
        Some(code) => {
            Some(Language::from_code(&code).ok_or_else(|| format!("unknown language {code}"))?)
        }
        None => None,
    };
    let forms = Forms { lang: lang.unwrap_or_default() };
    i18n::set_language(forms.lang);
    let fonts = resources::fonts();
    // --scale 2: drawn as at 200 % display scaling (layout stays at 96 dpi)
    if let Some(s) = value("--scale") {
        fonts.set_scale(s.parse()?);
    }

    // Development aid: advances of Tahoma 8 ("--advances text")
    if let Some(text) = value("--advances") {
        if let widgets::Face::Outline(f, _) = fonts.face("Tahoma", -11, false) {
            let mut lin = 0.0;
            for (c, l, h, d) in f.debug_advances(&text) {
                println!("{c} linear {l:.3} (sum {lin:.3}) hinted {h:?} hdmx {d:?}");
                lin += l;
            }
        }
        return Ok(());
    }

    // Development aid: hex dump of a region of a PNG ("--pixels file.png x,y,w,h")
    if let Some(file) = value("--pixels") {
        let region: Vec<i32> =
            args.last().unwrap().split(',').filter_map(|v| v.parse().ok()).collect();
        let bmp = widgets::Bitmap::load_png(&file)?;
        let [x, y, w, h] = region[..] else { return Err("region x,y,w,h expected".into()) };
        print!("     ");
        for i in x..x + w {
            print!("{:>7}", i);
        }
        println!();
        for j in y..y + h {
            print!("{j:>4} ");
            for i in x..x + w {
                print!(" {:06X}", bmp.get(i, j).map(|c| c.0).unwrap_or(0));
            }
            println!();
        }
        return Ok(());
    }

    // Development aid: enlarged crop ("--zoom file.png x,y,w,h factor out.png")
    if let Some(file) = value("--zoom") {
        let i = args.iter().position(|a| a == "--zoom").unwrap();
        let region: Vec<i32> = args[i + 2].split(',').filter_map(|v| v.parse().ok()).collect();
        let f: i32 = args[i + 3].parse()?;
        let bmp = widgets::Bitmap::load_png(&file)?;
        let [x, y, w, h] = region[..] else { return Err("region x,y,w,h expected".into()) };
        let mut out = widgets::Bitmap::new((w * f) as u32, (h * f) as u32, widgets::Rgb(0));
        for j in 0..h {
            for k in 0..w {
                if let Some(c) = bmp.get(x + k, y + j) {
                    out.fill_rect(widgets::Rect::new(k * f, j * f, f, f), c);
                }
            }
        }
        out.save_png(&args[i + 4])?;
        return Ok(());
    }

    if let Some(refdir) = value("--check") {
        let diffs = value("--diffs");
        if let Some(d) = &diffs {
            std::fs::create_dir_all(d)?;
        }
        let mut names: Vec<String> = std::fs::read_dir(&refdir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .map(|p| p.file_stem().unwrap().to_string_lossy().to_string())
            .collect();
        names.sort();
        println!("{:<32} {:>9} {:>8} {:>8}  strong area", "form", "size", "equal%", "strong%");
        let (mut sum_equal, mut count) = (0.0, 0);
        for name in names {
            let reference =
                widgets::Bitmap::load_png(Path::new(&refdir).join(format!("{name}.png")))?;
            // `form-N`: settings dialog with page N embedded; `form`: the form as designed
            let (form_name, page) = match name.rsplit_once('-') {
                Some((f, p)) if p.parse::<usize>().is_ok() => {
                    (f.to_string(), Some(p.parse().unwrap()))
                }
                _ => (name.clone(), None),
            };
            // `form-menu`: the form with a menu open
            let (form_name, menu) = match name.strip_suffix("-menu") {
                Some(f) => (f.to_string(), true),
                None => (form_name, false),
            };
            let mut form = forms.form(&form_name, page, &fonts)?;
            if menu {
                form.open_menu(main_win::CONNECTION_MENU);
            }
            let rendered = form.render(&fonts);
            let d = compare::compare(&reference, &rendered);
            let size_ok = if (reference.width(), reference.height())
                == (rendered.width(), rendered.height())
            {
                "ok".to_string()
            } else {
                format!("{}x{}", rendered.width(), rendered.height())
            };
            let area =
                d.bounds.map(|(x0, y0, x1, y1)| format!("{x0},{y0}-{x1},{y1}")).unwrap_or_default();
            println!(
                "{:<32} {:>9} {:>8.2} {:>8.2}  {}",
                name,
                size_ok,
                d.equal_percent(),
                d.strong_percent(),
                area
            );
            sum_equal += d.equal_percent();
            count += 1;
            if let Some(dir) = &diffs {
                d.image.save_png(Path::new(dir).join(format!("{name}-diff.png")))?;
                rendered.save_png(Path::new(dir).join(format!("{name}.png")))?;
            }
        }
        println!("mean equal: {:.2}% over {count} forms", sum_equal / count.max(1) as f64);
        return Ok(());
    }

    if let Some(dir) = value("--render-all") {
        std::fs::create_dir_all(&dir)?;
        for name in forms.names() {
            let form = forms.form(name, Some(0), &fonts)?;
            form.render(&fonts).save_png(Path::new(&dir).join(format!("{name}.png")))?;
            println!("{name}");
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--selftest-axudp") {
        paxon::selftest::axudp(|s| println!("{s}"))?;
        println!("AXUDP self test passed");
        return Ok(());
    }

    // the program: no arguments but these
    let program_args = ["--lang", "--config", "--import-reg"];
    let program_flags = ["--import-registry"];
    if args.iter().enumerate().all(|(i, a)| {
        program_args.contains(&a.as_str())
            || program_flags.contains(&a.as_str())
            || (i > 0 && program_args.contains(&args[i - 1].as_str()))
    }) {
        let import = match value("--import-reg") {
            Some(f) => Some(paxon::setup::Import::RegFile(PathBuf::from(f))),
            None => args
                .iter()
                .any(|a| a == "--import-registry")
                .then_some(paxon::setup::Import::Registry),
        };
        return run_program(lang, &fonts, value("--config").map(PathBuf::from), import);
    }

    let page = value("--page").and_then(|p| p.parse().ok()).or(Some(0));

    // A form live in a window; the events of its controls are printed, some menu items open
    // dialogs.
    if let Some(name) = value("--run") {
        let form = forms.live_form(&name, page, &fonts)?;
        let (result, _) =
            widgets::window::run_app(form, &fonts, |cx, event| on_event(&forms, cx, event))?;
        println!("DialogResult {result:?}");
        return Ok(());
    }

    let Some(name) = value("--render") else {
        eprintln!(
            "usage: paxon --render <form> [--page <n>] [--lang EN|FR] [--out <file.png>] [--show]"
        );
        eprintln!("       paxon --run <form> [--page <n>] [--lang EN|FR]");
        eprintln!("       paxon --render-all <dir> [--lang EN|FR]");
        eprintln!("       paxon --check <reference dir> [--diffs <dir>] [--scale 2]");
        std::process::exit(2);
    };
    let form = forms.form(&name, page, &fonts)?;
    let bmp = form.render(&fonts);
    if let Some(out) = value("--out") {
        bmp.save_png(&out)?;
    }
    if args.iter().any(|a| a == "--show") {
        let title = if form.caption().is_empty() { &name } else { form.caption() }.to_string();
        widgets::window::show(&title, bmp)?;
    }
    Ok(())
}
