//! The forms drawn with the built-in fonts, and the list of their hashes `tests/renders.txt`:
//! for `renders.rs` here and for the same test in WebAssembly (`paxon-web/tests/renders.rs`).

use i18n::Language;
use paxon::form_set::Forms;
use paxon::forms::settings;
use std::collections::BTreeMap;
use widgets::interact::Interaction;
use widgets::{Bitmap, Control, Fonts, Scale};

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

/// Draws every form in German and English at 100 % and 200 %: its line of the list by
/// `scale/language/form`. `image` gets each picture, by scale, language and form.
pub fn draw_all(mut image: impl FnMut(i32, &str, &str, &Bitmap)) -> BTreeMap<String, String> {
    let fonts = paxon::resources::fonts();
    paxon::resources::register_glyphs(&fonts);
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
                let key = format!("{scale}/{}/{name}", lang.code());
                assert!(
                    reused.pixels() == bmp.pixels() && reused.width() == bmp.width(),
                    "{key} drawn into a used bitmap differs"
                );
                image(scale, lang.code(), &name, &bmp);
                let line = format!("{:016x} {} {}", hash(&bmp), bmp.width(), bmp.height());
                assert!(now.insert(key.clone(), line).is_none(), "{key} twice");
            }
        }
    }
    i18n::set_language(Language::German);
    now
}

/// What differs between the forms drawn `now` and the list `recorded` (the text of
/// `tests/renders.txt`), a line each.
pub fn differences(now: &BTreeMap<String, String>, recorded: &str) -> Vec<String> {
    let recorded: BTreeMap<&str, &str> = recorded
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split_once(' ').unwrap_or_else(|| panic!("renders.txt: {l:?}")))
        .collect();
    let mut wrong = Vec::new();
    for (key, line) in now {
        match recorded.get(key.as_str()) {
            None => wrong.push(format!("{key}: not in the list")),
            Some(r) if r != line => wrong.push(format!("{key}: {line}, recorded {r}")),
            Some(_) => {}
        }
    }
    for key in recorded.keys().filter(|k| !now.contains_key(**k)) {
        wrong.push(format!("{key}: in the list, but no such form"));
    }
    wrong
}
