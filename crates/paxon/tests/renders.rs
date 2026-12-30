//! Pixel baseline of the forms: every form (the settings dialog with each page) in German and
//! English at 100 % and 200 %, drawn with the built-in fonts only, as `paxon-dev --render-all`
//! draws it in CI. A hash of the pixels per image is compared with the checked-in list
//! `tests/renders.txt`, so that a change that draws wrongly on every system alike (and leaves
//! the control trees of `form_trees.rs` as they are) shows.
//!
//! `PAXON_BLESS=1 cargo test -p paxon --release --test renders` rewrites the list;
//! `PAXON_RENDER_DUMP=<dir>` writes the images (`<scale>-<language>-<form>.png`), to compare
//! them with those of the state before. `paxon-web/tests/renders.rs` compares the same list in
//! WebAssembly.

mod drawn;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn list_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/renders.txt")
}

const HEADER: &str = "\
# Hashes of the forms drawn with the built-in fonts (crates/paxon/tests/renders.rs).
# Rewritten by: PAXON_BLESS=1 cargo test -p paxon --release --test renders
# scale/language/form hash width height
";

#[test]
fn the_forms_are_drawn_as_recorded() {
    // SAFETY: the only test of this program, and nothing else runs yet: the fonts read the
    // variable when they are made, below.
    unsafe { std::env::set_var("PAXON_FONTS_ONLY", "1") };
    let dump = std::env::var_os("PAXON_RENDER_DUMP").map(PathBuf::from);
    if let Some(dir) = &dump {
        std::fs::create_dir_all(dir).unwrap();
    }
    let now = drawn::draw_all(|scale, lang, name, bmp| {
        if let Some(dir) = &dump {
            bmp.save_png(dir.join(format!("{scale}-{lang}-{name}.png"))).unwrap();
        }
    });

    if std::env::var_os("PAXON_BLESS").is_some() {
        let mut text = HEADER.to_string();
        for (key, line) in &now {
            writeln!(text, "{key} {line}").unwrap();
        }
        std::fs::write(list_file(), text).unwrap();
        return;
    }

    let text = std::fs::read_to_string(list_file()).expect("tests/renders.txt");
    let wrong = drawn::differences(&now, &text);
    assert!(
        wrong.is_empty(),
        "the forms are drawn otherwise than tests/renders.txt records:\n  {}\n\
         PAXON_RENDER_DUMP=<dir> writes the images (compare with those of the state before); \
         if the change is meant, PAXON_BLESS=1 records it.",
        wrong.join("\n  ")
    );
}
