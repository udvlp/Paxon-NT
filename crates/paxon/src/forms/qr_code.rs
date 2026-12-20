//! The core switcher, Reachable from other computers › QR code: the access line of a new client
//! as a QR code to scan and as text to copy.

use super::dsl::{ctl, label, ok, window};
use i18n::Language;
use i18n::form::qr_code as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "qr_code";
    pub const IMAGE: &str = "image";
    pub const NOTE: &str = "note";
    pub const LINE: &str = "line";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        280,
        389,
        Window {
            caption: tr(t::TITLE),
            border: Border::Dialog,
            buttons: CaptionButtons {
                system_menu: false,
                minimize: false,
                maximize: false,
                ..Default::default()
            },
            placement: Placement::CenterOnOwner,
            ..Default::default()
        },
    )
    .children([
        // the code's modules stretched to the square, one pixel each in the picture
        ctl(id::IMAGE, Kind::Image(Image { stretch: true, ..Default::default() }))
            .at(8, 8, 264, 264),
        label(id::NOTE, tr(t::NOTE)).transparent().wrap().at(8, 278, 264, 48),
        ctl(id::LINE, Kind::Edit(Edit { read_only: true, word_wrap: false, ..Default::default() }))
            .at(8, 330, 264, 21)
            .tab(0),
        ok(id::OK, tr(t::OK)).at(193, 358, 79, 23).tab(1),
    ])
    .finish(fonts)
}
