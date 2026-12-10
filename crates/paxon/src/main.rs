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
//! paxon --check <reference dir> [--diffs <dir>] [--scale 2] [--baseline <file.tsv> [--bless]]
//! paxon --version
//! ```
//!
//! `<form>` is a module of `paxon::forms`, e.g. `settings` or `send_file`.

// a GUI program without a console window of its own (instance::attach_console)
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod args;
mod compare;
mod crash;
mod instance;
mod resources;
mod session;
use paxon::version;

use args::{Args, Mode};
use i18n::Language;
use paxon::forms::command::id as command;
use paxon::forms::connect::id as connect;
use paxon::forms::info::id as info;
use paxon::forms::main::id as main_win;
use paxon::forms::settings::id as settings;
use paxon::forms::settings::{PAGES as SETTINGS_PAGES, embed_page};
use paxon::forms::unhandled_exception::id as error_dlg;
use std::path::{Path, PathBuf};
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};
use widgets::{Control, Fonts};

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
            let sub = self.load(SETTINGS_PAGES[page].0, fonts)?;
            embed_page(&mut form, page, sub, fonts);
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
        for (sub, tab) in SETTINGS_PAGES {
            let sub = self.load(sub, fonts)?;
            form.embed(tab, sub, fonts);
        }
        let (_, tab) = SETTINGS_PAGES[page.unwrap_or(0).min(SETTINGS_PAGES.len() - 1)];
        if let Some(pc) = form.find_mut(settings::PAGES) {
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
            Err(e) => paxon::log::error(format_args!("{unit}: {e}")),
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

/// The settings, where they are saved (none: they are not) and the station database opened
/// with them.
type Opened = (config::Config, Option<PathBuf>, app::OpenedDatabase);

/// How far the start before the main window has come (`AppEvent::Preparing`).
enum Start {
    /// Not begun: the settings, their file (the data of the program is in its folder) and
    /// where they are saved (none: they are not).
    Settings(config::Config, Option<PathBuf>, Option<PathBuf>),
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
    // ... on a port named in a file that goes at the end (instance::stop_listening)
    #[cfg(not(windows))]
    let listening = settings.clone();
    // the App Paths entry (HKEY_CURRENT_USER); not for a start with
    // --config (another settings file: a portable or test start leaves the registry alone)
    if file.is_none()
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = config::Config::register_app_path(&exe);
    }
    let mut loaded = paxon::setup::load_config(file, import);
    // the defaults in place of settings that could not be read do not tell how many channels
    // there were: those that have a text buffer are there again
    if loaded.channels_unknown() {
        let highest = loaded.data_folder().and_then(app::App::highest_text_buffer);
        loaded.keep_channels(highest);
    }
    // `file`: the settings file, in whose folder the data of the program is; `path`: where
    // the settings are saved, none for a file that must stay as it is
    let paxon::setup::Loaded { mut config, file, path, note, damaged, incomplete } = loaded;
    // the error log next to the settings, from the first thing there is to tell
    if let Some(d) = file.as_deref().and_then(Path::parent) {
        paxon::log::init(d);
    }
    if let Some(n) = note {
        paxon::log::error(format_args!("{n}"));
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
    // a settings file that could not be read, or in parts only: told in a message box once
    // the main window runs
    let mut settings_report =
        damaged.map(|d| d.message()).or_else(|| incomplete.map(|i| i.message()));
    // unhandled errors are reported in the error dialog, with its texts
    if let Ok(dlg) = forms.load(error_dlg::FORM, fonts) {
        let caption = dlg.caption();
        let caption = if caption.is_empty() { "Paxon" } else { caption }.to_string();
        let intro = dlg.find(error_dlg::INTRO).map(|l| l.caption().to_string()).unwrap_or_default();
        crash::install(caption, intro);
    }
    // the forms show images from here on
    app::image_list_init(fonts, &config);
    let mut form = forms.load(main_win::FORM, fonts)?;
    app::restore_placement(&mut form, &config.windows.main, fonts);
    app::editor_gutter(&mut form, fonts);
    // "Paxon NT 4.0.4005"
    form.set_caption(&instance::window_caption());
    app::build_main_window(&mut form, fonts, &config);
    let data = file.as_deref().and_then(std::path::Path::parent);
    // the console buffers of the earlier Paxon (Delphi) are taken over only for the settings
    // in their usual place
    let legacy = (file.is_some() && file == config::Config::default_path())
        .then(app::legacy_text_buffers)
        .flatten();
    app::load_text_buffers(&mut form, data, legacy.as_deref(), config.general.channels as usize);
    let splash_enabled = config.general.splash_screen;
    let mut start = Start::Settings(config, file, path);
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
                    let mut finish =
                        |cx: &mut Context, splash: &mut app::Splash, (config, path, db): Opened| {
                            let mut a =
                                app::App::start_with(config, path, db, wake.clone(), &mut |t| {
                                    splash.status(cx, t)
                                });
                            if let Some(text) = settings_report.take() {
                                a.report_at_start(text);
                            }
                            a.started(cx, std::mem::take(splash), wake.clone());
                            a
                        };
                    start = match std::mem::replace(&mut start, Start::Done) {
                        Start::Settings(mut config, file, path) => {
                            splash.status(cx, i18n::tr!(i18n::main::INIT_STATIONS));
                            // (the database is next to the settings file, saved or not)
                            let db = app::App::open_database(&mut config, file.as_deref());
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
    #[cfg(not(windows))]
    if let Some(s) = &listening {
        instance::stop_listening(s);
    }
    session::done();
    result?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    instance::attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // nothing runs on a command line that is not understood
    let Args { mode, lang, scale } = match args::parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("paxon: {e}\n{}", args::USAGE);
            std::process::exit(2);
        }
    };
    if mode == Mode::Version {
        println!("Paxon {} (Build {})\n{}", version::VERSION, version::BUILD, version::COPYRIGHT);
        return Ok(());
    }
    // the texts in the language of --lang (the program's own setting comes in run_program)
    let forms = Forms { lang: lang.unwrap_or_default() };
    i18n::set_language(forms.lang);
    let fonts = resources::fonts();
    // the forms' buttons show their glyphs in every mode
    resources::register_glyphs(&fonts);
    // --scale 2: the forms rendered as at 200 % display scaling (layout stays at 96 dpi)
    let drawn = fonts.at(scale.unwrap_or(1));
    match mode {
        Mode::Version => {}
        // Development aid: advances of Tahoma 8 ("--advances text")
        Mode::Advances { text } => {
            if let widgets::Face::Outline(f, _) = fonts.face("Tahoma", -11, false) {
                let mut lin = 0.0;
                for (c, l, h, d) in f.debug_advances(&text) {
                    println!("{c} linear {l:.3} (sum {lin:.3}) hinted {h:?} hdmx {d:?}");
                    lin += l;
                }
            }
        }
        // Development aid: hex dump of a region of a PNG ("--pixels file.png x,y,w,h")
        Mode::Pixels { file, region } => pixels(&file, region)?,
        // Development aid: enlarged crop ("--zoom file.png x,y,w,h factor out.png")
        Mode::Zoom { file, region, factor, out } => zoom(&file, region, factor, &out)?,
        Mode::Check { reference, diffs, baseline, bless } => {
            let baseline = baseline.as_deref().map(|file| (file, bless));
            if !check(&forms, drawn, &reference, diffs.as_deref(), baseline)? {
                std::process::exit(1);
            }
        }
        Mode::RenderAll { dir } => {
            std::fs::create_dir_all(&dir)?;
            for name in forms.names() {
                let form = forms.form(name, Some(0), &fonts)?;
                form.render(drawn).save_png(Path::new(&dir).join(format!("{name}.png")))?;
                println!("{name}");
            }
        }
        Mode::SelfTest => {
            paxon::selftest::axudp(|s| println!("{s}"))?;
            println!("AXUDP self test passed");
        }
        Mode::Run { config, import } => run_program(lang, &fonts, config, import)?,
        // A form live in a window; the events of its controls are printed, some menu items
        // open dialogs.
        Mode::RunForm { form, page } => {
            let form = forms.live_form(&form, Some(page), &fonts)?;
            let (result, _) =
                widgets::window::run_app(form, &fonts, |cx, event| on_event(&forms, cx, event))?;
            println!("DialogResult {result:?}");
        }
        Mode::Render { form: name, page, out, show } => {
            let form = forms.form(&name, Some(page), &fonts)?;
            let bmp = form.render(drawn);
            if let Some(out) = out {
                bmp.save_png(&out)?;
            }
            if show {
                let title =
                    if form.caption().is_empty() { &name } else { form.caption() }.to_string();
                widgets::window::show(&title, bmp)?;
            }
        }
    }
    Ok(())
}

/// Development aid: the hex dump of a region of a PNG.
fn pixels(file: &str, [x, y, w, h]: args::Region) -> Result<(), Box<dyn std::error::Error>> {
    let bmp = widgets::Bitmap::load_png(file)?;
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
    Ok(())
}

/// Development aid: the region of a PNG enlarged `f` times, written to `out`.
fn zoom(
    file: &str,
    [x, y, w, h]: args::Region,
    f: i32,
    out: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let bmp = widgets::Bitmap::load_png(file)?;
    // (a region without pixels gives an image of one pixel, no size that wraps around)
    let size = |n: i32| (n.max(0).saturating_mul(f)).clamp(1, 16384) as u32;
    let mut big = widgets::Bitmap::new(size(w), size(h), widgets::Rgb(0));
    for j in 0..h.min(16384) {
        for k in 0..w.min(16384) {
            if let Some(c) = bmp.get(x + k, y + j) {
                big.fill_rect(widgets::Rect::new(k * f, j * f, f, f), c);
            }
        }
    }
    big.save_png(out)?;
    Ok(())
}

/// `--check`: every image of the folder `refdir` compared with the form of its name as it
/// is drawn now; with `diffs` the images drawn and their differences are written there.
/// With `baseline` (the file, and whether to write it) the differing pixels of every image
/// are held against the recorded ones (`reference/expect-100.tsv`, `expect-200.tsv`): false
/// if a count rose.
fn check(
    forms: &Forms,
    drawn: widgets::ScaledFonts<'_>,
    refdir: &str,
    diffs: Option<&str>,
    baseline: Option<(&str, bool)>,
) -> Result<bool, Box<dyn std::error::Error>> {
    if let Some(d) = diffs {
        std::fs::create_dir_all(d)?;
    }
    let mut names: Vec<String> = std::fs::read_dir(refdir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().to_string())
        .collect();
    names.sort();
    println!("{:<32} {:>9} {:>8} {:>8}  strong area", "form", "size", "equal%", "strong%");
    let (mut sum_equal, mut count) = (0.0, 0);
    let mut counts = compare::Baseline::new();
    for name in names {
        let reference = widgets::Bitmap::load_png(Path::new(refdir).join(format!("{name}.png")))?;
        // `form-N`: settings dialog with page N embedded; `form`: the form as designed
        let (form_name, page) = match name.rsplit_once('-') {
            Some((f, p)) if p.parse::<usize>().is_ok() => (f.to_string(), Some(p.parse().unwrap())),
            _ => (name.clone(), None),
        };
        // `form-menu`: the form with a menu open
        let (form_name, menu) = match name.strip_suffix("-menu") {
            Some(f) => (f.to_string(), true),
            None => (form_name, false),
        };
        let mut form = forms.form(&form_name, page, drawn.logical())?;
        if menu {
            form.open_menu(main_win::CONNECTION_MENU);
        }
        let rendered = form.render(drawn);
        let d = compare::compare(&reference, &rendered);
        let same_size =
            (reference.width(), reference.height()) == (rendered.width(), rendered.height());
        let size_ok = if same_size {
            "ok".to_string()
        } else {
            format!("{}x{}", rendered.width(), rendered.height())
        };
        counts.insert(
            name.clone(),
            compare::Counts { differing: d.differing, strong: d.strong, size_ok: same_size },
        );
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
        if let Some(dir) = diffs {
            d.image.save_png(Path::new(dir).join(format!("{name}-diff.png")))?;
            rendered.save_png(Path::new(dir).join(format!("{name}.png")))?;
        }
    }
    println!("mean equal: {:.2}% over {count} forms", sum_equal / count.max(1) as f64);
    let Some((file, bless)) = baseline else { return Ok(true) };
    if bless {
        std::fs::write(file, compare::format_baseline(&counts))?;
        println!("baseline written: {file}");
        return Ok(true);
    }
    let recorded = compare::parse_baseline(&std::fs::read_to_string(file)?)
        .map_err(|e| format!("{file}: {e}"))?;
    let verdict = compare::judge(&recorded, &counts);
    for line in &verdict.better {
        println!("better  {line}");
    }
    for line in &verdict.worse {
        println!("WORSE   {line}");
    }
    if !verdict.worse.is_empty() {
        println!("{} of {count} forms worse than the baseline {file}", verdict.worse.len());
        return Ok(false);
    }
    if verdict.better.is_empty() {
        println!("as the baseline {file}");
    } else {
        println!("better than the baseline {file}: record it with --bless");
    }
    Ok(true)
}
