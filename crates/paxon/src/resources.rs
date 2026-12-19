//! The resources the program needs at run time: the console font Paxon.fon, the SVG images of
//! the image lists, pictures and button glyphs and those of the command bar, built into the program (build.rs,
//! from `resources/`). The dialog font is
//! the system's Segoe UI, else Selawik, built into the widgets (font.rs there).

use widgets::Fonts;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/resources.rs"));
}

/// The built-in image `name` (its path in `resources/images`, e.g. `DeviceReady.svg`).
pub fn image(name: &str) -> Option<&'static [u8]> {
    embedded::IMAGES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, data)| *data)
}

/// The SVG images of the image list in the folder `dir` of `resources/images`, by their index
/// (the number their name begins with); an empty slice where there is none.
pub fn image_list(dir: &str) -> Vec<&'static [u8]> {
    let mut images: Vec<&[u8]> = Vec::new();
    for (name, data) in embedded::IMAGES {
        let Some(file) = name.strip_prefix(dir).and_then(|n| n.strip_prefix('/')) else {
            continue;
        };
        let index: usize = file
            .split('-')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{name}: the name begins with the image's index"));
        if images.len() <= index {
            images.resize(index + 1, &[]);
        }
        images[index] = data;
    }
    images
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

/// The image of the console gutter (`resources/images/Console`) that marks a status line.
pub fn gutter_image(mark: paxcore::LineMark) -> u8 {
    match mark {
        paxcore::LineMark::Connected => 5,
        paxcore::LineMark::Disconnected => 6,
    }
}

/// Makes the button glyphs `glyph-<name>.svg` of `resources/images` known to the forms drawn
/// with `fonts` as `<name>`, the `glyph` of the forms' buttons.
pub fn register_glyphs(fonts: &Fonts) {
    fonts.update_assets(|assets| {
        for (file, data) in embedded::IMAGES {
            if let Some(name) = file.strip_prefix("glyph-").and_then(|f| f.strip_suffix(".svg")) {
                assets.set_glyph(name, widgets::images::Picture::from_svg(data));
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
    fn images_are_built_in_as_svg() {
        // every image reads, every button glyph has its size
        for (name, data) in super::embedded::IMAGES {
            let read = if name.ends_with(".svg") {
                widgets::images::Picture::from_svg(data).is_some()
            } else {
                widgets::glyph::Glyph::from_jpeg(data).is_some()
            };
            assert!(read, "{name}");
        }
        assert_eq!(super::image_list("ChannelState").len(), 3);
        let console = super::image_list("Console");
        assert_eq!(console.len(), 7);
        assert!(console[2].is_empty() && !console[6].is_empty());
        let fonts = super::fonts();
        super::register_glyphs(&fonts);
        let size = |g: &str| fonts.assets().glyph(g).map(|p| (p.width(), p.height()));
        assert_eq!(size("up"), Some((16, 16)));
        assert_eq!(size("down"), Some((16, 16)));
        assert_eq!(size("play"), Some((8, 9)));
        assert_eq!(size("templates"), Some((7, 4)));
    }

    #[test]
    fn console_font_is_built_in() {
        // the two sizes the console takes ("Paxon" and "Paxon Small"), no more
        let fonts = widgets::fon::read_fon(super::embedded::PAXON_FON).unwrap();
        let faces: Vec<&str> = fonts.iter().map(|f| f.face.as_str()).collect();
        assert_eq!(faces, ["Paxon 08x09", "Paxon 08x12"]);
    }
}
