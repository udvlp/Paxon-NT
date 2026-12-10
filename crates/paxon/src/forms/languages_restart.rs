//! The note that a new language needs a restart (Delphi's `LanguagesRestartFormU`). The program no
//! longer shows it, as a new language takes effect at once (`app/language.rs`); the form stays
//! for the comparison with the reference screenshot (`paxon-dev --check`).

use super::dsl::{label, ok, window};
use i18n::Language;
use i18n::form::languages_restart as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages_restart";
    pub const MESSAGE_DE: &str = "message_de";
    pub const MESSAGE_EN: &str = "message_en";
    pub const MESSAGE_FR: &str = "message_fr";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        259,
        147,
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
        label(id::MESSAGE_DE, tr(t::MESSAGE_DE)).wrap().at(6, 12, 247, 26),
        label(id::MESSAGE_EN, tr(t::MESSAGE_EN)).wrap().at(6, 48, 247, 26),
        label(id::MESSAGE_FR, tr(t::MESSAGE_FR)).wrap().at(6, 84, 247, 26),
        ok(id::OK, tr(t::OK)).at(90, 120, 79, 23).tab(0),
    ])
    .finish(fonts)
}
