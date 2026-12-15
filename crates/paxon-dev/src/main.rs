//! `paxon-dev`: the developer tool of Paxon, not shipped in the packages. Renders the forms,
//! runs single forms in a window, compares them with the reference images of the Delphi
//! version, tests the AXUDP path.
//!
//! ```text
//! paxon-dev --render <form> [--page <n>] [--lang EN|FR] [--scale <f>] [--out <file.png>] [--show]
//! paxon-dev --run <form> [--page <n>] [--lang EN|FR]
//! paxon-dev --render-all <dir> [--lang EN|FR] [--scale <f>]
//! paxon-dev --check <reference dir> [--diffs <dir>] [--scale 2] [--baseline <file.tsv> [--bless]]
//! paxon-dev --selftest-axudp
//! paxon-dev --advances <text> | --pixels <file.png> <x,y,w,h> | --zoom <file.png> <x,y,w,h> <factor> <out.png>
//! ```
//!
//! Text is smoothed in grey, the same on every system; `--smoothing rgb` (or `bgr`, `mono`,
//! `system`) draws it otherwise.
//!
//! `<form>` is a module of `paxon::forms`, e.g. `settings` or `send_file`.

mod args;

use args::{Args, Mode};
use paxon::compare;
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Args { mode, lang, scale, smoothing, dark } = match args::parse(&args) {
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
    let fonts = resources::fonts();
    // the forms' buttons show their glyphs in every mode
    resources::register_glyphs(&fonts);
    // --scale 2: the forms rendered as at 200 % display scaling (layout stays at 96 dpi);
    // --scale 1.25 as at 125 %
    let drawn = fonts.at(scale.unwrap_or_default());
    match mode {
        // advances of Tahoma 8 ("--advances text")
        Mode::Advances { text } => {
            if let widgets::Face::Outline(f, _) = fonts.face("Tahoma", -11, false) {
                let mut lin = 0.0;
                for (c, l, h, d) in f.debug_advances(&text) {
                    println!("{c} linear {l:.3} (sum {lin:.3}) hinted {h:?} hdmx {d:?}");
                    lin += l;
                }
            }
        }
        // hex dump of a region of a PNG ("--pixels file.png x,y,w,h")
        Mode::Pixels { file, region } => pixels(&file, region)?,
        // enlarged crop ("--zoom file.png x,y,w,h factor out.png")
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

/// `--check`: every image of the folder `refdir` compared with the form of its name as it
/// is drawn now; with `diffs` the images drawn and their differences are written there.
/// With `baseline` (the file, and whether to write it) the differing pixels of every image
/// are held against the recorded ones (`reference/expect-100.tsv`, `expect-200.tsv`): false
/// if a count rose. Writing records the counts that fell and new images; a count that rose
/// keeps its recorded value (and the result is false).
fn check(
    forms: &Forms,
    drawn: widgets::ScaledFonts<'_>,
    refdir: &str,
    diffs: Option<&str>,
    baseline: Option<(&str, bool)>,
) -> Result<bool, Box<dyn std::error::Error>> {
    if let Some(d) = diffs {
        // the images drawn have the names of the references: never over them
        let same = |a: &str, b: &str| {
            std::fs::canonicalize(a).ok().is_some_and(|a| std::fs::canonicalize(b).ok() == Some(a))
        };
        if same(d, refdir) {
            return Err("--diffs must not be the folder of the reference images".into());
        }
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
        let recorded = std::fs::read_to_string(file)
            .ok()
            .and_then(|t| compare::parse_baseline(&t).ok())
            .unwrap_or_default();
        let mut rose = 0;
        let merged: compare::Baseline = counts
            .iter()
            .map(|(name, &n)| {
                let Some(r) = recorded.get(name) else { return (name.clone(), n) };
                let kept = compare::Counts {
                    differing: n.differing.min(r.differing),
                    strong: n.strong.min(r.strong),
                    size_ok: n.size_ok || r.size_ok,
                };
                if kept != n {
                    println!("WORSE   {name}: kept as recorded");
                    rose += 1;
                }
                (name.clone(), kept)
            })
            .collect();
        std::fs::write(file, compare::format_baseline(&merged))?;
        println!("baseline written: {file}");
        if rose > 0 {
            println!("{rose} of {count} forms worse than the baseline {file}");
        }
        return Ok(rose == 0);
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
