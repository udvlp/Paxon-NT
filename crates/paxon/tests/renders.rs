//! Pixel baseline of the forms: every form (the settings dialog with each page) in German and
//! English at 100 % and 200 %, drawn with the built-in fonts only, as `paxon-dev --render-all`
//! draws it in CI. A hash of the pixels per image is compared with the checked-in list
//! `tests/renders.txt`, so that a change that draws wrongly on every system alike (and leaves
//! the control trees of `form_trees.rs` as they are) shows.
//!
//! `PAXON_BLESS=1 cargo test -p paxon --release --test renders` rewrites the list;
//! `PAXON_RENDER_DUMP=<dir>` writes the images (`<scale>-<language>-<form>.png`), to compare
//! them with those of the state before.

use i18n::Language;
use paxon::form_set::Forms;
use paxon::forms::settings;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use widgets::interact::Interaction;
use widgets::{Bitmap, Control, Fonts, Scale};

fn list_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/renders.txt")
}

/// FNV-1a, 64 bit, over the size and the pixels (0RGB, little-endian).
fn hash(bmp: &Bitmap) -> u64 {
    let bytes = [bmp.width(), bmp.height()]
        .into_iter()
        .chain(bmp.pixels().iter().copied())
        .flat_map(u32::to_le_bytes);
    bytes.fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3))
}

/// Every form at its first page, and the settings dialog with each of its pages
/// (`settings-N`).
fn all_forms(forms: &Forms, fonts: &Fonts) -> Vec<(String, Control)> {
    let mut out: Vec<(String, Control)> = forms
        .names()
        .filter(|n| *n != settings::id::FORM)
        .map(|n| (n.to_string(), forms.form(n, Some(0), fonts).expect(n)))
        .collect();
    for page in 0..settings::PAGES.len() {
        let form = forms.form(settings::id::FORM, Some(page), fonts).expect("settings");
        out.push((format!("{}-{page}", settings::id::FORM), form));
    }
    out
}

const HEADER: &str = "\
# Hashes of the forms drawn with the built-in fonts (crates/paxon/tests/renders.rs).
# Rewritten by: PAXON_BLESS=1 cargo test -p paxon --release --test renders
# scale/language/form hash width height
";

fn read_list(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (key, rest) = l.split_once(' ').unwrap_or_else(|| panic!("renders.txt: {l:?}"));
            (key.to_string(), rest.to_string())
        })
        .collect()
}

#[test]
fn the_forms_are_drawn_as_recorded() {
    // SAFETY: the only test of this program, and nothing else runs yet: the fonts read the
    // variable when they are made, below.
    unsafe { std::env::set_var("PAXON_FONTS_ONLY", "1") };
    let fonts = paxon::resources::fonts();
    paxon::resources::register_glyphs(&fonts);
    let dump = std::env::var_os("PAXON_RENDER_DUMP").map(PathBuf::from);
    if let Some(dir) = &dump {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut now = BTreeMap::new();
    // every form drawn once more into one bitmap, as a window draws its frames: the same image
    let (ia, mut reused) = (Interaction::default(), Bitmap::new(0, 0, widgets::color::Rgb(0)));
    for lang in [Language::German, Language::English] {
        let forms = Forms::new(lang);
        i18n::set_language(lang);
        for (name, form) in all_forms(&forms, &fonts) {
            for scale in [1, 2] {
                let bmp = form.render(fonts.at(Scale::whole(scale)));
                ia.render_into(&form, fonts.at(Scale::whole(scale)), &mut reused);
                assert!(
                    reused.pixels() == bmp.pixels() && reused.width() == bmp.width(),
                    "{scale}/{}/{name} drawn into a used bitmap differs",
                    lang.code()
                );
                let key = format!("{scale}/{}/{name}", lang.code());
                if let Some(dir) = &dump {
                    let file = format!("{scale}-{}-{name}.png", lang.code());
                    bmp.save_png(dir.join(file)).unwrap();
                }
                let line = format!("{:016x} {} {}", hash(&bmp), bmp.width(), bmp.height());
                assert!(now.insert(key.clone(), line).is_none(), "{key} twice");
            }
        }
    }
    i18n::set_language(Language::German);

    if std::env::var_os("PAXON_BLESS").is_some() {
        let mut text = HEADER.to_string();
        for (key, line) in &now {
            writeln!(text, "{key} {line}").unwrap();
        }
        std::fs::write(list_file(), text).unwrap();
        return;
    }

    let text = std::fs::read_to_string(list_file()).expect("tests/renders.txt");
    let recorded = read_list(&text);
    let mut wrong = Vec::new();
    for (key, line) in &now {
        match recorded.get(key) {
            None => wrong.push(format!("{key}: not in the list")),
            Some(r) if r != line => wrong.push(format!("{key}: {line}, recorded {r}")),
            Some(_) => {}
        }
    }
    for key in recorded.keys().filter(|k| !now.contains_key(*k)) {
        wrong.push(format!("{key}: in the list, but no such form"));
    }
    assert!(
        wrong.is_empty(),
        "the forms are drawn otherwise than tests/renders.txt records:\n  {}\n\
         PAXON_RENDER_DUMP=<dir> writes the images (compare with those of the state before); \
         if the change is meant, PAXON_BLESS=1 records it.",
        wrong.join("\n  ")
    );
}
