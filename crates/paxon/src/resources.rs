//! The resources the program needs at run time: the console font Paxon.fon, the bitmaps of
//! the image lists and the SVG images of the command bar, built into the program (build.rs,
//! from `resources/`). The dialog font is
//! the system's Segoe UI, else Selawik, built into the widgets (font.rs there).

use widgets::Fonts;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/resources.rs"));
}

/// The built-in bitmap `name` (a file of `resources/images`, e.g. `Toolbar-small-high.bmp`).
pub fn image(name: &str) -> Option<&'static [u8]> {
    embedded::IMAGES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, data)| *data)
}

/// The SVG images of the command bar and menus (`resources/toolbar`), by their index in the
/// image list; an empty slice where there is none.
pub fn toolbar_svg() -> Vec<&'static [u8]> {
    let count = embedded::TOOLBAR_SVG.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
    let mut images: Vec<&[u8]> = vec![&[]; count];
    for &(i, data) in embedded::TOOLBAR_SVG {
        images[i] = data;
    }
    images
}

/// The image of the console gutter (`Console-high.bmp`) that marks a status line.
pub fn gutter_image(mark: paxcore::LineMark) -> u8 {
    match mark {
        paxcore::LineMark::Connected => 5,
        paxcore::LineMark::Disconnected => 6,
    }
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

/// The fonts: Paxon.fon built in, the others as the widgets find them.
pub fn fonts() -> Fonts {
    Fonts::with_fon_data(embedded::PAXON_FON, &[])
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
