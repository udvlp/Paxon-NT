//! The dialog that picks the language.

use super::dsl::{ctl, label, ok, window};
use i18n::Language;
use i18n::form::languages as t;
use widgets::widget::*;
use widgets::{Control, Fonts};

/// Names of the controls of this form.
pub mod id {
    pub const FORM: &str = "languages";
    pub const PROMPT_1: &str = "prompt_1";
    pub const PROMPT_2: &str = "prompt_2";
    pub const LANGUAGE_LIST: &str = "language_list";
    pub const OK: &str = "ok";
}

/// The form with the texts of `lang`, laid out.
pub fn build(lang: Language, fonts: &Fonts) -> Control {
    let tr = |id: i18n::Id| id.text_in(lang).to_string();
    window(
        id::FORM,
        223,
        213,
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
        // "Language" in the languages of the list, in its order, as in the Windows setup
        // (Portuguese: as in Spanish)
        label(id::PROMPT_1, tr(t::PROMPT_1)).at(6, 6, 211, 13),
        label(id::PROMPT_2, tr(t::PROMPT_2)).at(6, 22, 211, 13),
        ctl(
            id::LANGUAGE_LIST,
            Kind::ListView(ListView {
                columns: vec![Column {
                    caption: tr(t::LANGUAGE_LIST_COLUMN_1),
                    width: 190,
                    ..Default::default()
                }],
                show_headers: false,
                read_only: true,
                double_click_events: true,
                ..Default::default()
            }),
        )
        .at(6, 41, 211, 137)
        .tab(0),
        ok(id::OK, tr(t::OK)).at(72, 184, 79, 23).disabled().tab(1),
    ])
    .finish(fonts)
}
