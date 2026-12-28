//! `paxon-dev`: the developer tool of Paxon, not shipped in the packages. Renders the forms,
//! runs single forms in a window, tests the AXUDP path.
//!
//! ```text
//! paxon-dev --render <form> [--page <n>] [--lang <l>] [--scale <f>] [--out <file.png>] [--show]
//! paxon-dev --run <form> [--page <n>] [--lang <l>]
//!   (both: [--marks], the status marks of the menu bar shown, the main window's)
//! paxon-dev --render-all <dir> [--lang <l>] [--scale <f>]
//!   (<l>: DE|EN|FR|ES|IT|PT|NL)
//! paxon-dev --handbook <dir> [--lang <l>]
//!   (the pictures of the handbook, `paxon::scenes`: <dir>/<language>/<scene>.png and scenes.json)
//! paxon-dev --selftest-axudp
//! paxon-dev --dump-proto <file | ->
//! paxon-dev --advances <text> [--out <file.png>] | --pixels <file.png> <x,y,w,h> | --zoom <file.png> <x,y,w,h> <factor> <out.png>
//! ```
//!
//! Text is smoothed in grey, the same on every system; `--smoothing rgb` (or `bgr`, `mono`,
//! `system`) draws it otherwise.
//!
//! `<form>` is a module of `paxon::forms`, e.g. `settings` or `send_file`.

mod args;
mod dump;

use args::{Args, Mode};
use i18n::Language;
use paxon::form_set::{Forms, action_of};
use paxon::forms::command::id as command;
use paxon::forms::connect::id as connect;
use paxon::forms::info::id as info;
use paxon::forms::main::id as main_win;
use paxon::forms::settings::id as settings;
use paxon::resources;
use std::path::Path;
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};

/// The reactions for `--run`: the main window's menu and toolbar open the settings, connect,
/// command and info dialogs; the dialogs close on their buttons and keys.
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
        | AppEvent::ZoomWheel(_)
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
                Flow::UsedUp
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Args { mode, lang, scale, smoothing, dark, marks } = match args::parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("paxon-dev: {e}\n{}", args::USAGE);
            std::process::exit(2);
        }
    };
    widgets::color::set_dark(dark);
    // before the fonts are made: their glyphs are kept
    if let Some(s) = smoothing {
        widgets::smoothing::set(s);
    }
    let forms = Forms::new(lang.unwrap_or_default());
    i18n::set_language(forms.lang());
    // Segoe UI where the system has it, else Selawik (with PAXON_FONTS_ONLY on every system,
    // so the renders are the same everywhere)
    let fonts = resources::fonts();
    // the forms' buttons show their glyphs in every mode
    resources::register_glyphs(&fonts);
    // --scale 2: the forms rendered as at 200 % display scaling (layout stays at 96 dpi);
    // --scale 1.25 as at 125 %
    let drawn = fonts.at(scale.unwrap_or_default());
    match mode {
        // advances of the dialog font at the drawing scale ("--advances text"), with --out
        // the text drawn black on white
        Mode::Advances { text, out } => {
            let face = drawn.dialog(false);
            if let widgets::Face::Outline(f, big) = &face {
                let mut lin = 0.0;
                for (c, l, h, d) in big.as_ref().unwrap_or(f).debug_advances(&text) {
                    println!("{c} linear {l:.3} (sum {lin:.3}) hinted {h:?} hdmx {d:?}");
                    lin += l;
                }
            }
            if let Some(out) = out {
                let s = scale.unwrap_or_default();
                let (w, h) = (face.text_width(&text) + 8, face.height() + 8);
                let mut b = widgets::Bitmap::with_scale(
                    s.px(w).max(1) as u32,
                    s.px(h).max(1) as u32,
                    widgets::color::WINDOW,
                    s,
                );
                face.draw(&mut b, 4, 4, &text, widgets::color::WINDOW_TEXT);
                b.save_png(&out)?;
            }
        }
        // hex dump of a region of a PNG ("--pixels file.png x,y,w,h")
        Mode::Pixels { file, region } => pixels(&file, region)?,
        // enlarged crop ("--zoom file.png x,y,w,h factor out.png")
        Mode::Zoom { file, region, factor, out } => zoom(&file, region, factor, &out)?,
        Mode::RenderAll { dir } => {
            std::fs::create_dir_all(&dir)?;
            for name in forms.names() {
                let form = forms.form(name, Some(0), &fonts)?;
                form.render(drawn).save_png(Path::new(&dir).join(format!("{name}.png")))?;
                println!("{name}");
            }
        }
        Mode::Handbook { dir } => {
            let langs = lang.map_or(Language::ALL.to_vec(), |l| vec![l]);
            for l in langs {
                handbook(&Path::new(&dir).join(l.code().to_lowercase()), l)?;
            }
        }
        Mode::DumpProto { file } => {
            let text = if file == "-" {
                std::io::read_to_string(std::io::stdin())?
            } else {
                std::fs::read_to_string(&file)?
            };
            print!("{}", dump::dump(&text));
        }
        Mode::SelfTest => {
            paxon::selftest::axudp(|s| println!("{s}"))?;
            println!("AXUDP self test passed");
        }
        // A form live in a window; the events of its controls are printed, some menu items
        // open dialogs.
        Mode::RunForm { form, page } => {
            let mut form = forms.live_form(&form, Some(page), &fonts)?;
            if marks {
                with_marks(&mut form);
            }
            let (result, _) =
                widgets::window::run_app(form, &fonts, |cx, event| on_event(&forms, cx, event))?;
            println!("DialogResult {result:?}");
        }
        Mode::Render { form: name, page, out, show } => {
            let mut form = forms.form(&name, Some(page), &fonts)?;
            if marks {
                with_marks(&mut form);
            }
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

/// The pictures of the handbook in `lang`, at 200 % for sharp text on every screen, and
/// `scenes.json` with their titles, sizes and numbered marks for the website.
fn handbook(dir: &Path, lang: Language) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let fonts = paxon::scenes::fonts();
    let mut list = serde_json::Map::new();
    for scene in &paxon::scenes::ALL {
        let p = scene.draw(lang, &fonts, widgets::Scale::whole(2));
        p.bitmap.save_png(dir.join(format!("{}.png", scene.id)))?;
        let tenths = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
        let marks: Vec<_> = p
            .marks
            .iter()
            .map(|m| serde_json::json!({"n": m.number, "x": tenths(m.x), "y": tenths(m.y)}))
            .collect();
        let entry = serde_json::json!({
            "title": p.title,
            "width": p.bitmap.width() / 2,
            "height": p.bitmap.height() / 2,
            "marks": marks,
        });
        list.insert(scene.id.into(), entry);
        println!("{} {}", lang.code(), scene.id);
    }
    let mut text = serde_json::to_string_pretty(&list)?;
    text.push('\n');
    std::fs::write(dir.join("scenes.json"), text)?;
    Ok(())
}

/// `--marks`: the status marks of the form's bars shown, each with its name as hint, all
/// well; a list (the core switcher) named "Core", a new version as that for a core.
fn with_marks(form: &mut widgets::Control) {
    let mut any = false;
    form.for_each_item_mut(&mut |i| {
        if let Some(m) = &mut i.mark {
            any = true;
            i.visible = true;
            m.tone = widgets::status_mark::Tone::Good;
            i.hint.clone_from(&i.name);
            if m.drop_down && i.caption.is_empty() {
                i.caption = "Core".into();
            }
            if m.symbol == widgets::status_mark::Symbol::Update {
                m.tone = widgets::status_mark::Tone::None;
                i.caption = format!("Core {}", paxon::version::RELEASE);
            }
        }
    });
    if !any {
        eprintln!("{} has no status marks", form.name);
    }
}

/// The hex dump of a region of a PNG.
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

/// The region of a PNG enlarged `f` times, written to `out`.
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
