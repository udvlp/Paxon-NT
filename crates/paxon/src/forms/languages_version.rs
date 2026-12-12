//! The note on a language of another version.

use super::dsl::{label, ok, window};
use i18n::Language;
use i18n::form::languages_version as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages_version";
    pub const MESSAGE_DE: &str = "message_de";
    pub const MESSAGE_EN: &str = "message_en";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        331,
        146,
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
        // three lines each (two in Paxon 3): Wine's Tahoma is wider
        label(id::MESSAGE_DE, tr(t::MESSAGE_DE)).wrap().at(6, 12, 319, 39),
        label(id::MESSAGE_EN, tr(t::MESSAGE_EN)).wrap().at(6, 64, 319, 39),
        ok(id::OK, tr(t::OK)).at(126, 119, 79, 23).tab(0),
    ])
    .finish(fonts)
}
