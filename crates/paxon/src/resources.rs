//! The resources the program needs at run time: the console font Paxon.fon and the bitmaps of
//! the image lists, built into the program (build.rs, from `resources/`).
//!
//! Tahoma (the dialog font) is not built in, it is not free: the system's Tahoma is used where
//! there is one (Windows, macOS); otherwise Wine's metric-compatible Tahoma (LGPL), which the
//! packages ship as separate files in a `fonts` directory next to the program
//! (packaging/linux). `PAXON_FONTS` (see font.rs in widgets) comes before both.

use std::path::{Path, PathBuf};
use widgets::{Face, Fonts};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/resources.rs"));
}

/// The built-in bitmap `name` (a file of `resources/images`, e.g. `Toolbar-small-high.bmp`).
pub fn image(name: &str) -> Option<&'static [u8]> {
    embedded::IMAGES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, data)| *data)
}

/// Makes the button glyphs `glyph-<name>.bmp` of `resources/images` known to the forms drawn
/// with `fonts` as `<name>`, the `glyph` of the forms' buttons.
pub fn register_glyphs(fonts: &Fonts) {
    fonts.update_assets(|assets| {
        for (file, data) in embedded::IMAGES {
            if let Some(name) = file.strip_prefix("glyph-").and_then(|f| f.strip_suffix(".bmp")) {
                assets.set_glyph(name, widgets::glyph::Glyph::from_bmp(data));
            }
        }
    });
}

/// SendFileVariables.rtf in `lang` (the placeholders of the send templates, shown in the
/// templates dialog).
pub fn send_file_variables(lang: i18n::Language) -> &'static [u8] {
    lang.pick(
        include_bytes!("../../../resources/rtf/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/ENU/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/FRA/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/ESP/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/ITA/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/PTG/SendFileVariables.rtf"),
        include_bytes!("../../../resources/rtf/NLD/SendFileVariables.rtf"),
    )
}

/// Directories next to the program where packages put the free Tahoma replacement:
/// `fonts` beside the executable (Windows zip, Linux tar.gz), `../share/paxon/fonts` (Linux
/// installed under a prefix, AppImage), `../Resources/fonts` (macOS bundle).
fn shipped_font_dirs() -> Vec<PathBuf> {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
    else {
        return Vec::new();
    };
    [dir.join("fonts"), dir.join("../share/paxon/fonts"), dir.join("../Resources/fonts")]
        .into_iter()
        .filter(|d| d.is_dir())
        .collect()
}

/// The fonts: Paxon.fon built in; Tahoma from the system, else the one shipped next to the
/// program.
pub fn fonts() -> Fonts {
    let make = |extra: &[PathBuf]| Fonts::with_fon_data(embedded::PAXON_FON, extra);
    let fonts = make(&[]);
    if matches!(fonts.face("Tahoma", -11, false), Face::Outline(..)) {
        return fonts;
    }
    let shipped = shipped_font_dirs();
    if shipped.is_empty() { fonts } else { make(&shipped) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn console_font_is_built_in() {
        // the two sizes the console takes ("Paxon" and "Paxon Small"), no more
        let fonts = widgets::fon::read_fon(super::embedded::PAXON_FON).unwrap();
        let faces: Vec<&str> = fonts.iter().map(|f| f.face.as_str()).collect();
        assert_eq!(faces, ["Paxon 08x09", "Paxon 08x12"]);
    }
}
