//! A window's frames: drawn over the frame before, nothing of which may be left, whatever the
//! scale and the colours.

use i18n::Language;
use paxon::form_set::Forms;
use paxon::forms::settings;
use widgets::color::{self, Rgb};
use widgets::interact::Interaction;
use widgets::{Bitmap, Control, Fonts, Scale};

/// Each form with one of its pages, the settings dialog with each.
fn all_forms(fonts: &Fonts) -> Vec<Control> {
    let forms = Forms::new(Language::German);
    let pages = |n: &str| if n == settings::id::FORM { settings::PAGES.len() } else { 1 };
    let form = |(n, page)| forms.form(n, Some(page), fonts).expect(n);
    forms.names().flat_map(|n| (0..pages(n)).map(move |p| (n, p))).map(form).collect()
}

#[test]
fn nothing_of_the_frame_before_is_left() {
    let fonts = paxon::resources::fonts();
    paxon::resources::register_glyphs(&fonts);
    let ia = Interaction::default();
    for form in all_forms(&fonts) {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0].map(Scale::from_factor) {
            let (w, h) = scale.size(form.rect.w as u32, form.rect.h as u32);
            for dark in [false, true] {
                color::set_dark(dark);
                let [a, b] = [Rgb(0xFF00FF), Rgb(0x00FF00)].map(|before| {
                    let mut bmp = Bitmap::new(w, h, before);
                    ia.render_into(&form, fonts.at(scale), &mut bmp);
                    bmp
                });
                assert_eq!((a.width(), a.height()), (w, h), "{}", form.name);
                assert!(a.pixels() == b.pixels(), "{} {scale:?} dark: {dark}", form.name);
            }
        }
    }
    color::set_dark(false);
}
